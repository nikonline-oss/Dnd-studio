//! The session server end to end: real HTTP and WS on a local port (ADR-0022).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // test code

use std::collections::VecDeque;
use std::path::Path;
use std::time::Duration;

use dnd_db::{
    ARCHIVE_FORMAT, ArchiveLimits, ArchiveManifest, CampaignDb, CampaignEngine, LocalUser,
    read_archive, write_archive,
};
use dnd_game_core::{Actor, IntentWindow, SplitMix64};
use dnd_protocol::arbitrary::v7;
use dnd_protocol::*;
use dnd_session_server::{Config, CreatedSession, Joined, Limits, Server};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::{self, Message, client::IntoClientRequest};

const HOST_TOKEN: &str = "host-token-for-tests-0123";

// The test world: a shared map with the player's token and a GM-layer token, a hidden map with a
// token, a shared and a GM-only journal entry, and one map image per map.
const SHARED_MAP: u128 = 0x10;
const HIDDEN_MAP: u128 = 0x11;
const PLAYER_TOKEN: u128 = 0x20;
const GM_TOKEN: u128 = 0x21;
const HIDDEN_TOKEN: u128 = 0x22;
const SHARED_ENTRY: u128 = 0x30;
const GM_ENTRY: u128 = 0x31;
const SHARED_IMAGE: &[u8] = b"shared map image";
const HIDDEN_IMAGE: &[u8] = b"hidden map image";

fn sha(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn gm_intent(intent: Intent) -> IntentEnvelope {
    IntentEnvelope {
        intent_id: IntentId::new_v7(),
        expected_version: None,
        ts_ms: 0,
        intent,
    }
}

fn asset(n: u128, image: &[u8]) -> AssetDto {
    AssetDto {
        id: AssetId(v7(n)),
        usage: AssetUsage::Map,
        sha256: sha(&[image, b"original"].concat()),
        mime: "image/png".into(),
        size_bytes: 1,
        original_name: None,
        width: 100,
        height: 100,
        display_sha256: None,
        thumbnail_sha256: sha(image),
        tiles: Vec::new(),
        folder_id: None,
        version: Version::INITIAL,
    }
}

/// Builds the test campaign and returns its archive.
async fn campaign_archive(dir: &Path) -> Vec<u8> {
    let folder = dir.join("campaign");
    std::fs::create_dir_all(folder.join("assets")).unwrap();
    let gm = LocalUser {
        id: UserId(v7(1)),
        name: "Game Master".into(),
        role: Role::Gm,
    };
    let db = CampaignDb::create(&folder.join("campaign.sqlite"), "Lost Mine", &gm, 0)
        .await
        .unwrap();
    let mut engine =
        CampaignEngine::load(db, IntentWindow::DEFAULT, Box::new(SplitMix64::new(1)), 0)
            .await
            .unwrap();
    let actor = Actor {
        user_id: gm.id,
        role: Role::Gm,
    };
    let (shared_asset, hidden_asset) = (asset(0x40, SHARED_IMAGE), asset(0x41, HIDDEN_IMAGE));
    for image in [SHARED_IMAGE, HIDDEN_IMAGE] {
        std::fs::write(folder.join(format!("assets/{}.webp", sha(image))), image).unwrap();
    }
    engine
        .commit_events(
            vec![
                Event::AssetRegistered {
                    asset: Box::new(shared_asset.clone()),
                },
                Event::AssetRegistered {
                    asset: Box::new(hidden_asset.clone()),
                },
            ],
            Some(gm.id),
            0,
        )
        .await
        .unwrap();
    let map = |n, asset: &AssetDto, visible| Intent::CreateMap {
        id: MapId(v7(n)),
        name: format!("Map {n}"),
        description: String::new(),
        background_asset_id: Some(asset.id),
        width: 1000,
        height: 1000,
        grid: Grid::default(),
        visible_to_players: visible,
    };
    let token = |n, map, layer| Intent::CreateToken {
        id: TokenId(v7(n)),
        map_id: MapId(v7(map)),
        character_id: None,
        asset_id: None,
        name: format!("Token {n}"),
        x: 0,
        y: 0,
        rotation: 0.0,
        scale: 1.0,
        layer,
        visible: true,
        disposition: TokenDisposition::Neutral,
    };
    let entry = |n, visibility| Intent::CreateJournalEntry {
        id: JournalEntryId(v7(n)),
        folder_id: None,
        title: format!("Entry {n}"),
        markdown: format!("text {n}"),
        visibility,
        players_can_edit: false,
        table: None,
    };
    for intent in [
        map(SHARED_MAP, &shared_asset, true),
        map(HIDDEN_MAP, &hidden_asset, false),
        token(PLAYER_TOKEN, SHARED_MAP, TokenLayer::Tokens),
        token(GM_TOKEN, SHARED_MAP, TokenLayer::Gm),
        token(HIDDEN_TOKEN, HIDDEN_MAP, TokenLayer::Tokens),
        entry(SHARED_ENTRY, JournalVisibility::Players),
        entry(GM_ENTRY, JournalVisibility::Gm),
    ] {
        let (outcome, _) = engine.submit(&gm_intent(intent), &actor, 0).await.unwrap();
        assert!(
            matches!(outcome, IntentOutcome::Accepted { .. }),
            "{outcome:?}"
        );
    }
    let copy = dir.join("copy.sqlite");
    engine.db().copy_to(&copy).await.unwrap();
    engine.close().await.unwrap();
    let archive = dir.join("campaign.zip");
    write_archive(
        &archive,
        &copy,
        &folder.join("assets"),
        &ArchiveManifest {
            format: ARCHIVE_FORMAT,
            name: "Lost Mine".into(),
            exported_at_ms: 0,
            generator: "test".into(),
        },
        false,
    )
    .unwrap();
    std::fs::read(archive).unwrap()
}

struct Harness {
    server: Server,
    http: reqwest::Client,
    _dir: tempfile::TempDir,
    archive: Vec<u8>,
}

impl Harness {
    async fn start(limits: Limits) -> Self {
        // In a workspace build reqwest may have no default TLS provider (see Cargo.toml).
        let _ = rustls::crypto::ring::default_provider().install_default();
        let dir = tempfile::tempdir().unwrap();
        let archive = campaign_archive(dir.path()).await;
        let server = Server::start(Config {
            data_dir: dir.path().join("data"),
            bind: "127.0.0.1:0".parse().unwrap(),
            host_token: HOST_TOKEN.into(),
            public_url: None,
            limits,
        })
        .await
        .unwrap();
        Self {
            server,
            http: reqwest::Client::new(),
            _dir: dir,
            archive,
        }
    }

    async fn default() -> Self {
        Self::start(relaxed()).await
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.server.addr)
    }

    async fn upload(&self, token: &str, archive: Vec<u8>) -> reqwest::Response {
        let form = reqwest::multipart::Form::new().part(
            "archive",
            reqwest::multipart::Part::bytes(archive).file_name("c.zip"),
        );
        self.http
            .post(self.url("/api/sessions"))
            .bearer_auth(token)
            .multipart(form)
            .send()
            .await
            .unwrap()
    }

    async fn create(&self) -> CreatedSession {
        let response = self.upload(HOST_TOKEN, self.archive.clone()).await;
        assert_eq!(response.status(), 201);
        response.json().await.unwrap()
    }

    async fn join_raw(&self, session: SessionId, body: serde_json::Value) -> reqwest::Response {
        self.http
            .post(self.url(&format!("/api/sessions/{session}/join")))
            .json(&body)
            .send()
            .await
            .unwrap()
    }

    async fn join_gm(&self, created: &CreatedSession) -> Joined {
        let response = self
            .join_raw(
                created.session_id,
                serde_json::json!({ "gm_key": created.gm_key }),
            )
            .await;
        assert_eq!(response.status(), 200);
        response.json().await.unwrap()
    }

    async fn join_player(&self, created: &CreatedSession, name: &str) -> Joined {
        // Codes may be typed in lower case and without the dash.
        let code = created.access_code.replace('-', "").to_lowercase();
        let response = self
            .join_raw(
                created.session_id,
                serde_json::json!({ "access_code": code, "name": name }),
            )
            .await;
        assert_eq!(response.status(), 200);
        response.json().await.unwrap()
    }

    async fn connect(&self, session: SessionId, token: &str) -> Ws {
        self.try_connect(session, token).await.unwrap()
    }

    async fn try_connect(&self, session: SessionId, token: &str) -> Result<Ws, tungstenite::Error> {
        let mut request = format!("ws://{}/ws/sessions/{session}", self.server.addr)
            .into_client_request()
            .unwrap();
        request
            .headers_mut()
            .insert("authorization", format!("Bearer {token}").parse().unwrap());
        let (stream, _) = tokio_tungstenite::connect_async(request).await?;
        Ok(Ws {
            stream,
            stash: VecDeque::new(),
        })
    }
}

/// Limits that let tests connect often from one IP.
fn relaxed() -> Limits {
    Limits {
        connections_per_minute: 10_000,
        sweep_interval: Duration::from_secs(3600),
        ..Limits::default()
    }
}

struct Ws {
    stream: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    /// Messages drained from the socket while waiting on another one (see [`until_draining`]).
    stash: VecDeque<ServerMessage>,
}

impl Ws {
    async fn send(&mut self, body: ClientMessage) {
        let envelope = Envelope::new(MessageId::new_v7(), 0, body);
        self.send_raw(serde_json::to_string(&envelope).unwrap())
            .await;
    }

    async fn send_raw(&mut self, text: String) {
        self.stream.send(Message::Text(text.into())).await.unwrap();
    }

    async fn intent(&mut self, intent: Intent) -> IntentId {
        let envelope = gm_intent(intent);
        let id = envelope.intent_id;
        self.send(ClientMessage::Intent(Box::new(envelope))).await;
        id
    }

    /// The next server message: stashed (drained earlier) first, then text frames.
    async fn next(&mut self) -> ServerMessage {
        if let Some(stashed) = self.stash.pop_front() {
            return stashed;
        }
        self.next_envelope().await.body
    }

    async fn next_envelope(&mut self) -> Envelope<ServerMessage> {
        loop {
            let frame = tokio::time::timeout(Duration::from_secs(10), self.stream.next())
                .await
                .expect("timed out waiting for a message")
                .expect("connection ended")
                .unwrap();
            if let Message::Text(text) = frame {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    async fn snapshot(&mut self) -> Snapshot {
        match self.next().await {
            ServerMessage::Snapshot(snapshot) => *snapshot,
            other => panic!("expected a snapshot, got {other:?}"),
        }
    }

    async fn events(&mut self) -> EventBatch {
        match self.next().await {
            ServerMessage::Events(batch) => batch,
            other => panic!("expected events, got {other:?}"),
        }
    }

    /// The close frame's reason, once the server closes.
    async fn closed(&mut self) -> String {
        loop {
            let frame = tokio::time::timeout(Duration::from_secs(10), self.stream.next())
                .await
                .expect("timed out waiting for the close");
            match frame {
                Some(Ok(Message::Close(frame))) => {
                    return frame.map(|f| f.reason.to_string()).unwrap_or_default();
                }
                Some(Ok(_)) => {}
                None | Some(Err(_)) => return String::new(),
            }
        }
    }
}

fn ids<T>(items: &[T], id: impl Fn(&T) -> uuid::Uuid) -> Vec<uuid::Uuid> {
    let mut ids: Vec<_> = items.iter().map(id).collect();
    ids.sort();
    ids
}

#[tokio::test]
async fn presenting_hidden_art_grants_only_its_asset_and_revokes_it_when_closed() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let player = h.join_player(&created, "Viewer").await;
    let session = h.server.app.session(created.session_id).await.unwrap();
    let mut ws = h.connect(created.session_id, &player.token).await;
    ws.snapshot().await;
    let url = h.url(&format!(
        "/api/sessions/{}/assets/{}",
        created.session_id,
        sha(HIDDEN_IMAGE)
    ));
    assert!(
        !h.http
            .get(&url)
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    let outcome = session
        .submit(
            gm_intent(Intent::ShowImage {
                asset_id: AssetId(v7(0x41)),
            }),
            Actor {
                user_id: gm.user_id,
                role: gm.role,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(outcome, IntentOutcome::Accepted { .. }));
    let view = ws.snapshot().await;
    let show = view.presented_image.unwrap();
    assert_eq!(show.asset_id, AssetId(v7(0x41)));
    assert!(view.maps.iter().all(|m| m.id != MapId(v7(HIDDEN_MAP))));
    assert!(
        h.http
            .get(&url)
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    let mut reconnect = h.connect(created.session_id, &player.token).await;
    assert_eq!(
        reconnect
            .snapshot()
            .await
            .presented_image
            .as_ref()
            .map(|p| p.id),
        Some(show.id)
    );
    let mut hide = gm_intent(Intent::HideImage { id: show.id });
    hide.expected_version = Some(show.version);
    let outcome = session
        .submit(
            hide,
            Actor {
                user_id: gm.user_id,
                role: gm.role,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(outcome, IntentOutcome::Accepted { .. }));
    assert!(ws.snapshot().await.presented_image.is_none());
    assert!(
        !h.http
            .get(&url)
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn manual_check_groups_sync_personal_requests_and_a_gm_only_final_summary() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let one = h.join_player(&created, "One").await;
    let two = h.join_player(&created, "Two").await;
    let session = h.server.app.session(created.session_id).await.unwrap();
    let actor = Actor {
        user_id: gm.user_id,
        role: gm.role,
    };
    let characters = [CharacterId::new_v7(), CharacterId::new_v7()];
    for (id, owner, name) in [
        (characters[0], one.user_id, "Scout"),
        (characters[1], two.user_id, "Mage"),
    ] {
        let result = session
            .submit(
                gm_intent(Intent::CreateCharacter {
                    id,
                    character_kind: CharacterKind::Pc,
                    name: name.into(),
                    owner: Some(owner),
                    sheet_json: "{}".into(),
                }),
                actor,
            )
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(result, IntentOutcome::Accepted { .. }));
    }
    let mut gm_ws = h.connect(created.session_id, &gm.token).await;
    gm_ws.snapshot().await;
    let mut one_ws = h.connect(created.session_id, &one.token).await;
    one_ws.snapshot().await;
    let mut two_ws = h.connect(created.session_id, &two.token).await;
    two_ws.snapshot().await;
    let id = RollRequestId::new_v7();
    let outcome = session
        .submit(
            gm_intent(Intent::RequestRolls {
                id,
                label: "Notice".into(),
                dice: "d1+4".into(),
                characters: characters.to_vec(),
            }),
            actor,
        )
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(outcome, IntentOutcome::Accepted { .. }));
    let full = gm_ws.events().await;
    assert_eq!(
        full.events
            .iter()
            .filter(|e| matches!(e, Event::RollRequested { .. }))
            .count(),
        2
    );
    let first = one_ws.events().await;
    let second = two_ws.events().await;
    let request_for = |batch: &EventBatch, character: CharacterId| {
        let requests: Vec<_> = batch
            .events
            .iter()
            .filter_map(|e| match e {
                Event::RollRequested { request } => Some(request),
                _ => None,
            })
            .collect();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].character, character);
        requests[0].id
    };
    let one_id = request_for(&first, characters[0]);
    let two_id = request_for(&second, characters[1]);
    let mut fulfill = gm_intent(Intent::FulfillRollRequest { id: one_id });
    fulfill.expected_version = Some(Version(1));
    one_ws.send(ClientMessage::Intent(Box::new(fulfill))).await;
    let mut accepted = false;
    for _ in 0..2 {
        match one_ws.next().await {
            ServerMessage::Accepted(_) => accepted = true,
            ServerMessage::Events(batch) => assert!(!batch.events.iter().any(|e| matches!(e, Event::ChatMessagePosted { message } if matches!(message.system, Some(SystemMessage::RollsCollected { .. }))))),
            other => panic!("unexpected {other:?}"),
        }
    }
    assert!(accepted);
    gm_ws.events().await;
    two_ws.events().await;
    let mut fulfill = gm_intent(Intent::FulfillRollRequest { id: two_id });
    fulfill.expected_version = Some(Version(1));
    let outcome = session
        .submit(
            fulfill,
            Actor {
                user_id: two.user_id,
                role: two.role,
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(outcome, IntentOutcome::Accepted { .. }));
    let final_batch = gm_ws.events().await;
    assert_eq!(final_batch.events.iter().filter(|e| matches!(e, Event::ChatMessagePosted { message } if matches!(message.system, Some(SystemMessage::RollsCollected { .. })) && message.visibility == ChatVisibility::Gm)).count(), 1);
    for batch in [one_ws.events().await, two_ws.events().await] {
        assert!(!batch.events.iter().any(|e| matches!(e, Event::ChatMessagePosted { message } if matches!(message.system, Some(SystemMessage::RollsCollected { .. })))));
    }
    let history: Vec<ChatMessageDto> = h
        .http
        .get(h.url(&format!("/api/sessions/{}/chat", created.session_id)))
        .bearer_auth(&one.token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(
        !history
            .iter()
            .any(|m| matches!(m.system, Some(SystemMessage::RollsCollected { .. })))
    );
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn chat_history_pages_visible_messages_without_leaking_hidden_rolls() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let player = h.join_player(&created, "Reader").await;
    let session = h.server.app.session(created.session_id).await.unwrap();
    let mut visible = Vec::new();
    let mut all = Vec::new();
    for n in 0..226 {
        let id = ChatMessageId::new_v7();
        all.push(id);
        let intent = if n % 75 == 0 {
            visible.push(id);
            Intent::SendMessage {
                id,
                body: format!("Public {n}"),
            }
        } else {
            Intent::RollDice {
                id,
                expression: "1d6".into(),
                hidden: true,
                character_id: None,
                roll: None,
            }
        };
        assert!(matches!(
            session
                .submit(
                    gm_intent(intent),
                    Actor {
                        user_id: gm.user_id,
                        role: gm.role
                    }
                )
                .await
                .unwrap()
                .unwrap(),
            IntentOutcome::Accepted { .. }
        ));
    }
    let url = h.url(&format!("/api/sessions/{}/chat", created.session_id));
    assert_eq!(h.http.get(&url).send().await.unwrap().status(), 401);
    let page = h
        .http
        .get(format!("{url}?limit=3"))
        .bearer_auth(&player.token)
        .send()
        .await
        .unwrap();
    assert_eq!(page.status(), 200);
    let page: Vec<ChatMessageDto> = page.json().await.unwrap();
    assert_eq!(page.iter().map(|m| m.id).collect::<Vec<_>>(), visible[1..]);
    assert!(page.iter().all(dnd_game_core::chat_visible_to_players));
    let older: Vec<ChatMessageDto> = h
        .http
        .get(format!("{url}?before={}&limit=3", visible[1]))
        .bearer_auth(&player.token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(older.iter().map(|m| m.id).collect::<Vec<_>>(), visible[..1]);
    assert!(older[0].at_ms.is_some());
    let gm_page: Vec<ChatMessageDto> = h
        .http
        .get(format!("{url}?limit=10000"))
        .bearer_auth(&gm.token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let stats_url = h.url(&format!(
        "/api/sessions/{}/roll-statistics",
        created.session_id
    ));
    assert_eq!(h.http.get(&stats_url).send().await.unwrap().status(), 401);
    let public_stats: Vec<RollStatisticsDto> = h
        .http
        .get(&stats_url)
        .bearer_auth(&player.token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(public_stats.is_empty());
    let private_stats: Vec<RollStatisticsDto> = h
        .http
        .get(&stats_url)
        .bearer_auth(&gm.token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(private_stats.len(), 1);
    assert_eq!(private_stats[0].rolls, 222);
    let other_session = h.create().await;
    assert_eq!(
        h.http
            .get(h.url(&format!(
                "/api/sessions/{}/roll-statistics",
                other_session.session_id
            )))
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert_eq!(gm_page.len(), 200);
    assert_eq!(gm_page.iter().map(|m| m.id).collect::<Vec<_>>(), all[26..]);
    assert!(
        gm_page
            .iter()
            .any(|m| m.visibility == ChatVisibility::Gm && m.roll.is_some())
    );
    assert_eq!(
        h.http
            .get(format!("{url}?before=bad-id"))
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status(),
        400
    );
    let other = h.create().await;
    assert_eq!(
        h.http
            .get(h.url(&format!("/api/sessions/{}/chat", other.session_id)))
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn only_installed_plugin_packages_are_shared_with_session_participants() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let player = h.join_player(&created, "Reader").await;
    let bytes = dnd_plugin::pack_directory(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/system-srd5"),
    )
    .unwrap();
    let package = dnd_plugin::read_package(&bytes, dnd_plugin::PackageLimits::default()).unwrap();
    let url = h.url(&format!(
        "/api/sessions/{}/plugins/{}",
        created.session_id, package.sha256
    ));
    assert_eq!(h.http.get(&url).send().await.unwrap().status(), 401);
    let upload = h
        .http
        .post(h.url(&format!("/api/sessions/{}/assets", created.session_id)))
        .bearer_auth(&gm.token)
        .header("x-asset-sha256", &package.sha256)
        .header("x-asset-kind", "plugin")
        .body(bytes.clone())
        .send()
        .await
        .unwrap();
    assert_eq!(upload.status(), 204);
    // Uploading bytes does not publish the package before its install intent is committed.
    assert_eq!(
        h.http
            .get(&url)
            .bearer_auth(&gm.token)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    let session = h.server.app.session(created.session_id).await.unwrap();
    let actor = Actor {
        user_id: gm.user_id,
        role: gm.role,
    };
    assert!(matches!(
        session
            .submit(
                gm_intent(Intent::InstallPlugin {
                    plugin: Box::new(package.to_dto())
                }),
                actor
            )
            .await
            .unwrap()
            .unwrap(),
        IntentOutcome::Accepted { .. }
    ));
    for token in [&gm.token, &player.token] {
        let response = h.http.get(&url).bearer_auth(token).send().await.unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "application/zip");
        assert_eq!(
            response.headers()["cache-control"],
            "private, max-age=31536000, immutable"
        );
        assert_eq!(response.bytes().await.unwrap().as_ref(), bytes.as_slice());
    }
    let other = h.create().await;
    assert_eq!(
        h.http
            .get(h.url(&format!(
                "/api/sessions/{}/plugins/{}",
                other.session_id, package.sha256
            )))
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert!(matches!(
        session
            .submit(
                gm_intent(Intent::UninstallPlugin {
                    id: package.manifest.id
                }),
                actor
            )
            .await
            .unwrap()
            .unwrap(),
        IntentOutcome::Accepted { .. }
    ));
    assert_eq!(
        h.http
            .get(&url)
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn plugin_installs_require_uploaded_matching_packages_and_preserve_receipts() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let session = h.server.app.session(created.session_id).await.unwrap();
    let actor = Actor {
        user_id: gm.user_id,
        role: gm.role,
    };
    let bytes = dnd_plugin::pack_directory(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/system-generic-d6"),
    )
    .unwrap();
    let package = dnd_plugin::read_package(&bytes, dnd_plugin::PackageLimits::default()).unwrap();
    let envelope = gm_intent(Intent::InstallPlugin {
        plugin: Box::new(package.to_dto()),
    });
    let missing = session
        .submit(envelope.clone(), actor)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        missing,
        IntentOutcome::Rejected {
            reason: RejectReason::Invalid { .. }
        }
    ));
    let blocked = h
        .server
        .app
        .session_dir(created.session_id)
        .join(format!("assets/plugins/{}.dndplugin", package.sha256));
    std::fs::create_dir_all(&blocked).unwrap();
    assert_eq!(
        session
            .submit(envelope.clone(), actor)
            .await
            .unwrap()
            .unwrap(),
        missing
    );
    let after_io = gm_intent(Intent::InstallPlugin {
        plugin: Box::new(package.to_dto()),
    });
    assert!(
        session
            .submit(after_io.clone(), actor)
            .await
            .unwrap()
            .is_err()
    );
    std::fs::remove_dir(&blocked).unwrap();
    let uploaded = h
        .http
        .post(h.url(&format!("/api/sessions/{}/assets", created.session_id)))
        .bearer_auth(&gm.token)
        .header("x-asset-sha256", &package.sha256)
        .header("x-asset-kind", "plugin")
        .body(bytes)
        .send()
        .await
        .unwrap();
    assert_eq!(uploaded.status(), 204);
    assert_eq!(
        session.submit(envelope, actor).await.unwrap().unwrap(),
        missing
    );
    assert!(matches!(
        session.submit(after_io, actor).await.unwrap().unwrap(),
        IntentOutcome::Accepted { .. }
    ));
    let mut forged = package.to_dto();
    forged.name = Label::Text("Forged description".into());
    assert!(matches!(
        session
            .submit(
                gm_intent(Intent::InstallPlugin {
                    plugin: Box::new(forged)
                }),
                actor
            )
            .await
            .unwrap()
            .unwrap(),
        IntentOutcome::Rejected {
            reason: RejectReason::Invalid { .. }
        }
    ));
    let valid = gm_intent(Intent::InstallPlugin {
        plugin: Box::new(package.to_dto()),
    });
    let accepted = session.submit(valid.clone(), actor).await.unwrap().unwrap();
    assert!(matches!(accepted, IntentOutcome::Accepted { .. }));
    session
        .submit(
            gm_intent(Intent::UninstallPlugin {
                id: package.manifest.id,
            }),
            actor,
        )
        .await
        .unwrap()
        .unwrap();
    std::fs::remove_file(
        h.server
            .app
            .session_dir(created.session_id)
            .join(format!("assets/plugins/{}.dndplugin", package.sha256)),
    )
    .unwrap();
    assert_eq!(
        session.submit(valid, actor).await.unwrap().unwrap(),
        accepted
    );
    assert!(session.snapshot(Role::Gm).await.unwrap().plugins.is_empty());
    let before = session.snapshot(Role::Gm).await.unwrap().seq;
    for (id, app, dependencies, field) in [
        (
            "future",
            ">=999.0.0",
            serde_json::json!({}),
            "plugin.incompatible_app",
        ),
        (
            "needs-base",
            "*",
            serde_json::json!({"missing-base": "^1.0"}),
            "plugin.missing_dependency",
        ),
    ] {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        zip.start_file("manifest.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&serde_json::to_vec(&serde_json::json!({
            "format": 1, "id": id, "name": id, "version": "1.0.0", "kind": "content",
            "authors": ["test"], "license": "MIT", "app_compat": app, "dependencies": dependencies,
        })).unwrap()).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let package =
            dnd_plugin::read_package(&bytes, dnd_plugin::PackageLimits::default()).unwrap();
        let uploaded = h
            .http
            .post(h.url(&format!("/api/sessions/{}/assets", created.session_id)))
            .bearer_auth(&gm.token)
            .header("x-asset-sha256", &package.sha256)
            .header("x-asset-kind", "plugin")
            .body(bytes)
            .send()
            .await
            .unwrap();
        assert_eq!(uploaded.status(), 204);
        assert_eq!(
            session
                .submit(
                    gm_intent(Intent::InstallPlugin {
                        plugin: Box::new(package.to_dto())
                    }),
                    actor
                )
                .await
                .unwrap()
                .unwrap(),
            IntentOutcome::Rejected {
                reason: RejectReason::invalid(field)
            }
        );
    }
    assert_eq!(session.snapshot(Role::Gm).await.unwrap().seq, before);
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn gm_and_player_play_through_the_server() {
    let h = Harness::default().await;
    assert_eq!(
        h.upload("wrong-token-wrong-token", h.archive.clone())
            .await
            .status(),
        401
    );
    let created = h.create().await;
    assert_eq!(created.name, "Lost Mine");
    assert!(
        created
            .invite_url
            .ends_with(&format!("/api/sessions/{}", created.session_id))
    );
    let info: serde_json::Value = h
        .http
        .get(&created.invite_url)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(info["name"], "Lost Mine");
    assert_eq!(info["state"], "active");

    let wrong = h
        .join_raw(
            created.session_id,
            serde_json::json!({ "access_code": "AAAAA-AAAAA", "name": "Eve" }),
        )
        .await;
    assert_eq!(wrong.status(), 401);
    let gm = h.join_gm(&created).await;
    assert_eq!((gm.role, gm.user_id), (Role::Gm, UserId(v7(1))));
    let mira = h.join_player(&created, "Mira").await;
    assert_eq!(mira.role, Role::Player);

    let mut gm_ws = h.connect(created.session_id, &gm.token).await;
    let mut mira_ws = h.connect(created.session_id, &mira.token).await;
    let full = gm_ws.snapshot().await;
    let seen = mira_ws.snapshot().await;
    assert_eq!(full.tokens.len(), 3);
    assert_eq!(
        ids(&seen.tokens, |t| t.id.0),
        [v7(PLAYER_TOKEN)],
        "no GM-layer token, nothing of the hidden map"
    );
    assert_eq!(ids(&seen.maps, |m| m.id.0), [v7(SHARED_MAP)]);
    assert_eq!(ids(&seen.journal, |e| e.id.0), [v7(SHARED_ENTRY)]);
    assert_eq!(seen.assets.len(), 1);
    assert!(
        seen.users.iter().any(|u| u.name == "Mira"),
        "the joined player is a user"
    );

    // A player's chat message reaches both; the sender also gets `accepted`.
    let sent = mira_ws
        .intent(Intent::SendMessage {
            id: ChatMessageId::new_v7(),
            body: "hello".into(),
        })
        .await;
    let mut accepted = None;
    let mut mira_batch = None;
    for _ in 0..2 {
        match mira_ws.next().await {
            ServerMessage::Accepted(a) => accepted = Some(a),
            ServerMessage::Events(b) => mira_batch = Some(b),
            other => panic!("unexpected {other:?}"),
        }
    }
    let accepted = accepted.unwrap();
    assert_eq!(accepted.intent_id, sent);
    let gm_batch = gm_ws.events().await;
    assert_eq!(gm_batch.caused_by, Some(sent));
    assert_eq!(mira_batch.unwrap(), gm_batch);
    assert_eq!(gm_batch.last_seq(), accepted.seq);

    // The GM drags the GM-layer token: the player gets a placeholder with the same number.
    gm_ws
        .intent(Intent::MoveToken {
            id: TokenId(v7(GM_TOKEN)),
            x: 160,
            y: 160,
        })
        .await;
    let mut gm_moved = None;
    while gm_moved.is_none() {
        if let ServerMessage::Events(b) = gm_ws.next().await {
            gm_moved = Some(b);
        }
    }
    let gm_moved = gm_moved.unwrap();
    let hidden = mira_ws.events().await;
    assert_eq!(hidden.seq, gm_moved.seq);
    assert_eq!(hidden.events, [Event::Redacted]);

    // Revealing the hidden map: the player is sent a new snapshot with it.
    gm_ws
        .send(ClientMessage::Intent(Box::new(IntentEnvelope {
            intent_id: IntentId::new_v7(),
            expected_version: Some(Version(1)),
            ts_ms: 0,
            intent: Intent::UpdateMap {
                id: MapId(v7(HIDDEN_MAP)),
                name: None,
                description: None,
                grid: None,
                visible_to_players: Some(true),
            },
        })))
        .await;
    let revealed = mira_ws.snapshot().await;
    assert_eq!(
        ids(&revealed.maps, |m| m.id.0),
        [v7(SHARED_MAP), v7(HIDDEN_MAP)]
    );
    assert!(revealed.tokens.iter().any(|t| t.id.0 == v7(HIDDEN_TOKEN)));

    // Journal texts: only what the reader may see.
    for (id, expected) in [(GM_ENTRY, false), (SHARED_ENTRY, true)] {
        mira_ws
            .send(ClientMessage::GetJournalEntry {
                id: JournalEntryId(v7(id)),
            })
            .await;
        loop {
            if let ServerMessage::JournalEntry { entry, .. } = mira_ws.next().await {
                assert_eq!(entry.is_some(), expected);
                break;
            }
        }
    }
    gm_ws
        .send(ClientMessage::GetJournalEntry {
            id: JournalEntryId(v7(GM_ENTRY)),
        })
        .await;
    loop {
        if let ServerMessage::JournalEntry { entry, .. } = gm_ws.next().await {
            assert_eq!(entry.unwrap().markdown, format!("text {GM_ENTRY}"));
            break;
        }
    }

    // A forbidden intent is rejected for the sender only.
    let denied = mira_ws
        .intent(Intent::DeleteMap {
            id: MapId(v7(SHARED_MAP)),
        })
        .await;
    loop {
        if let ServerMessage::Rejected(r) = mira_ws.next().await {
            assert_eq!(r.intent_id, denied);
            break;
        }
    }
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn assets_are_served_to_those_who_may_see_them() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let mira = h.join_player(&created, "Mira").await;
    let get = |token: Option<String>, image: &[u8]| {
        let mut request = h.http.get(h.url(&format!(
            "/api/sessions/{}/assets/{}",
            created.session_id,
            sha(image)
        )));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        request.send()
    };
    let shared = get(Some(mira.token.clone()), SHARED_IMAGE).await.unwrap();
    assert_eq!(shared.status(), 200);
    assert_eq!(shared.headers()["content-type"], "image/webp");
    assert_eq!(
        shared.headers()["cache-control"],
        "private, max-age=31536000, immutable"
    );
    assert_eq!(shared.bytes().await.unwrap(), SHARED_IMAGE);
    assert_eq!(
        get(Some(mira.token.clone()), HIDDEN_IMAGE)
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        get(Some(gm.token.clone()), HIDDEN_IMAGE)
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(get(None, SHARED_IMAGE).await.unwrap().status(), 401);
    let bad = h
        .http
        .get(h.url(&format!(
            "/api/sessions/{}/assets/..%2F..%2Fserver.sqlite",
            created.session_id
        )))
        .bearer_auth(&gm.token)
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 404);
    for hash in [
        "A".repeat(64),
        "a".repeat(63),
        "a".repeat(65),
        "é".repeat(32),
    ] {
        let invalid = h
            .http
            .get(h.url(&format!(
                "/api/sessions/{}/assets/{hash}",
                created.session_id
            )))
            .bearer_auth(&gm.token)
            .send()
            .await
            .unwrap();
        assert_eq!(invalid.status(), 404, "invalid asset hash {hash:?}");
    }
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn asset_upload_checks_gm_hash_format_and_registration_visibility() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let player = h.join_player(&created, "Mira").await;
    let bytes = b"OggS offline ambience";
    let hash = sha(bytes);
    let upload = |token: String, hash: String, kind: &str| {
        h.http
            .post(h.url(&format!("/api/sessions/{}/assets", created.session_id)))
            .bearer_auth(token)
            .header("x-asset-sha256", hash)
            .header("x-asset-kind", kind)
            .body(bytes.to_vec())
            .send()
    };
    assert_eq!(
        upload(player.token.clone(), hash.clone(), "audio")
            .await
            .unwrap()
            .status(),
        403
    );
    for (role, expected) in [(Role::CoGm, 204), (Role::Spectator, 403)] {
        let token = format!("test-upload-{role:?}");
        h.server
            .app
            .db
            .insert_participant(
                &dnd_db::ParticipantRow {
                    id: uuid::Uuid::now_v7(),
                    session_id: created.session_id,
                    role,
                    name: "Upload fixture".into(),
                    user_id: gm.user_id,
                    status: dnd_db::ParticipantStatus::Disconnected,
                },
                &sha(token.as_bytes()),
                0,
            )
            .await
            .unwrap();
        assert_eq!(
            upload(token, hash.clone(), "audio").await.unwrap().status(),
            expected
        );
    }
    assert_eq!(
        upload(gm.token.clone(), "0".repeat(64), "audio")
            .await
            .unwrap()
            .status(),
        400
    );
    assert_eq!(
        upload(gm.token.clone(), hash.clone(), "../escape")
            .await
            .unwrap()
            .status(),
        400
    );
    assert_eq!(
        upload(gm.token.clone(), hash.clone(), "webp")
            .await
            .unwrap()
            .status(),
        400
    );
    for _ in 0..2 {
        assert_eq!(
            upload(gm.token.clone(), hash.clone(), "audio")
                .await
                .unwrap()
                .status(),
            204
        );
    }
    let url = h.url(&format!(
        "/api/sessions/{}/assets/{hash}",
        created.session_id
    ));
    assert_eq!(
        h.http
            .get(&url)
            .bearer_auth(&player.token)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    let mut connection = h.connect(created.session_id, &gm.token).await;
    connection.snapshot().await;
    let intent_id = connection
        .intent(Intent::RegisterAsset {
            asset: Box::new(AssetDto {
                id: AssetId::new_v7(),
                usage: AssetUsage::Audio,
                sha256: hash.clone(),
                mime: "audio/ogg".into(),
                size_bytes: i64::try_from(bytes.len()).unwrap(),
                original_name: Some("Ambience.ogg".into()),
                width: 0,
                height: 0,
                display_sha256: Some(hash.clone()),
                thumbnail_sha256: hash.clone(),
                tiles: vec![],
                folder_id: None,
                version: Version(1),
            }),
        })
        .await;
    loop {
        if let ServerMessage::Accepted(accepted) = connection.next().await
            && accepted.intent_id == intent_id
        {
            break;
        }
    }
    let fetched = h
        .http
        .get(&url)
        .bearer_auth(&gm.token)
        .send()
        .await
        .unwrap();
    assert_eq!(fetched.status(), 200);
    assert_eq!(fetched.bytes().await.unwrap().as_ref(), bytes);
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn tokens_reconnect_as_the_same_user_and_only_to_their_session() {
    let h = Harness::default().await;
    let (a, b) = (h.create().await, h.create().await);
    let mira = h.join_player(&a, "Mira").await;
    let first = h.connect(a.session_id, &mira.token).await;
    drop(first);
    let mut again = h.connect(a.session_id, &mira.token).await;
    let snapshot = again.snapshot().await;
    assert_eq!(
        snapshot.users.iter().filter(|u| u.name == "Mira").count(),
        1
    );
    assert!(snapshot.users.iter().any(|u| u.id == mira.user_id));

    match h.try_connect(b.session_id, &mira.token).await {
        Err(tungstenite::Error::Http(response)) => assert_eq!(response.status(), 401),
        other => panic!("expected 401, got {:?}", other.map(|_| ())),
    }
    match h.try_connect(a.session_id, "not-a-token").await {
        Err(tungstenite::Error::Http(response)) => assert_eq!(response.status(), 401),
        other => panic!("expected 401, got {:?}", other.map(|_| ())),
    }
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn the_gm_stops_and_exports_the_session() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let mira = h.join_player(&created, "Mira").await;
    let mut mira_ws = h.connect(created.session_id, &mira.token).await;
    mira_ws.snapshot().await;
    mira_ws
        .intent(Intent::SendMessage {
            id: ChatMessageId::new_v7(),
            body: "remember me".into(),
        })
        .await;
    mira_ws.next().await;
    mira_ws.next().await;

    let stop = |token: String| {
        h.http
            .post(h.url(&format!("/api/sessions/{}/stop", created.session_id)))
            .bearer_auth(token)
            .send()
    };
    assert_eq!(stop(mira.token.clone()).await.unwrap().status(), 403);
    assert_eq!(stop(gm.token.clone()).await.unwrap().status(), 204);
    assert_eq!(mira_ws.closed().await, "session_closed");

    let late = h
        .join_raw(
            created.session_id,
            serde_json::json!({ "access_code": created.access_code, "name": "Late" }),
        )
        .await;
    assert_eq!(late.status(), 410);

    let export = h
        .http
        .get(h.url(&format!("/api/sessions/{}/export", created.session_id)))
        .bearer_auth(&gm.token)
        .send()
        .await
        .unwrap();
    assert_eq!(export.status(), 200);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("e.zip"), export.bytes().await.unwrap()).unwrap();
    let (manifest, _) = read_archive(
        &dir.path().join("e.zip"),
        &dir.path().join("out"),
        ArchiveLimits::DEFAULT,
    )
    .unwrap();
    assert_eq!(manifest.name, "Lost Mine");
    let (db, _) = CampaignDb::open(&dir.path().join("out/campaign.sqlite"), 0)
        .await
        .unwrap();
    let chat = db.chat_history(None, 10).await.unwrap();
    assert!(chat.iter().any(|m| m.body == "remember me"));
    let (state, _) = db.load_state().await.unwrap();
    assert!(state.users.values().any(|u| u.name == "Mira"));
    db.close().await.unwrap();
    assert!(
        dir.path()
            .join(format!("out/assets/{}.webp", sha(SHARED_IMAGE)))
            .exists()
    );

    let by_player = h
        .http
        .get(h.url(&format!("/api/sessions/{}/export", created.session_id)))
        .bearer_auth(&mira.token)
        .send()
        .await
        .unwrap();
    assert_eq!(by_player.status(), 403);
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn limits_and_bad_input_are_refused() {
    let h = Harness::start(Limits {
        max_sessions: 1,
        max_participants: 2,
        messages_per_minute: 5,
        ..relaxed()
    })
    .await;

    let garbage = h.upload(HOST_TOKEN, b"not a zip".to_vec()).await;
    assert_eq!(garbage.status(), 400);
    let error: serde_json::Value = garbage.json().await.unwrap();
    assert_eq!(error["code"], "invalid_archive");

    let created = h.create().await;
    let second = h.upload(HOST_TOKEN, h.archive.clone()).await;
    assert_eq!(second.status(), 503);

    let mira = h.join_player(&created, "Mira").await;
    h.join_player(&created, "Bran").await;
    let third = h
        .join_raw(
            created.session_id,
            serde_json::json!({ "access_code": created.access_code, "name": "Cora" }),
        )
        .await;
    assert_eq!(third.status(), 409);

    // Too many messages in a minute.
    let mut ws = h.connect(created.session_id, &mira.token).await;
    ws.snapshot().await;
    for _ in 0..6 {
        ws.send(ClientMessage::Ping).await;
    }
    assert_eq!(ws.closed().await, "rate_limited");

    // Not JSON.
    let mut ws = h.connect(created.session_id, &mira.token).await;
    ws.snapshot().await;
    ws.send_raw("hello".into()).await;
    assert_eq!(ws.closed().await, "invalid_message");

    // An older client: told why, then closed.
    let mut ws = h.connect(created.session_id, &mira.token).await;
    ws.snapshot().await;
    let mut old = Envelope::new(
        MessageId::new_v7(),
        0,
        ClientMessage::Intent(Box::new(gm_intent(Intent::SendMessage {
            id: ChatMessageId::new_v7(),
            body: "hi".into(),
        }))),
    );
    old.v = PROTOCOL_VERSION - 1;
    ws.send_raw(serde_json::to_string(&old).unwrap()).await;
    match ws.next().await {
        ServerMessage::Rejected(r) => {
            assert!(matches!(r.reason, RejectReason::ProtocolMismatch { .. }));
        }
        other => panic!("expected a rejection, got {other:?}"),
    }
    assert_eq!(ws.closed().await, "protocol_mismatch");
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn idle_sessions_expire() {
    let h = Harness::start(Limits {
        session_ttl: Duration::from_millis(1),
        ..relaxed()
    })
    .await;
    let created = h.create().await;
    let mira = h.join_player(&created, "Mira").await;
    let mut ws = h.connect(created.session_id, &mira.token).await;
    ws.snapshot().await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    // Someone is connected: the session stays.
    h.server.app.sweep().await.unwrap();
    ws.send(ClientMessage::Ping).await;
    assert!(matches!(ws.next().await, ServerMessage::Pong));
    drop(ws);
    tokio::time::sleep(Duration::from_millis(100)).await;
    h.server.app.sweep().await.unwrap();
    let info: serde_json::Value = h
        .http
        .get(&created.invite_url)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(info["state"], "expired");
    assert_eq!(
        h.try_connect(created.session_id, &mira.token)
            .await
            .err()
            .map(|e| match e {
                tungstenite::Error::Http(r) => r.status().as_u16(),
                _ => 0,
            }),
        Some(410)
    );
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn silent_connections_are_closed() {
    let h = Harness::start(Limits {
        idle_timeout: Duration::from_millis(300),
        ..relaxed()
    })
    .await;
    let created = h.create().await;
    let mira = h.join_player(&created, "Mira").await;
    let mut ws = h.connect(created.session_id, &mira.token).await;
    ws.snapshot().await;
    // Pings keep it open past the timeout…
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_millis(150)).await;
        ws.send(ClientMessage::Ping).await;
        assert!(matches!(ws.next().await, ServerMessage::Pong));
    }
    // …silence does not.
    assert_eq!(ws.closed().await, "timeout");
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn the_root_says_the_server_works() {
    let h = Harness::default().await;
    let page = h.http.get(h.url("/")).send().await.unwrap();
    assert_eq!(page.status(), 200);
    assert!(
        page.headers()["content-type"]
            .to_str()
            .unwrap()
            .starts_with("text/html")
    );
    let text = page.text().await.unwrap();
    assert!(text.contains("Сервер сессий работает"));
    assert!(text.contains(env!("CARGO_PKG_VERSION")));
    assert!(!text.contains("{version}"));
    h.server.stop().await.unwrap();
}

/// The next message `pick` accepts from `ws`, also draining `other` into its stash: a socket
/// nobody reads eventually fills its send buffer (the plugin rules batch is large), and then
/// that connection's own intents stop reaching the session.
async fn until<T>(ws: &mut Ws, mut pick: impl FnMut(ServerMessage) -> Option<T>) -> T {
    loop {
        if let Some(found) = pick(ws.next().await) {
            return found;
        }
    }
}

async fn until_draining<T>(
    ws: &mut Ws,
    other: &mut Ws,
    mut pick: impl FnMut(ServerMessage) -> Option<T>,
) -> T {
    loop {
        let msg = tokio::select! {
            msg = ws.next() => msg,
            envelope = other.next_envelope() => {
                other.stash.push_back(envelope.body);
                continue;
            }
        };
        if let Some(found) = pick(msg) {
            return found;
        }
    }
}

fn secret_trigger(zone: ZoneId, node: BoardNodeId, condition: &str) -> TriggerDef {
    TriggerDef {
        map_ids: Vec::new(),
        name: "Secret passage".into(),
        enabled: true,
        once: true,
        event: TriggerEvent::RollInZone {
            zone,
            rolls: vec!["perception".into()],
        },
        tokens: Vec::new(),
        condition: Some(condition.into()),
        steps: vec![TriggerStep {
            when: None,
            action: TriggerAction::Reveal {
                target: RevealTarget::Node { id: node },
            },
        }],
    }
}

/// The scenario of ADR-0024 through the server: a perception check in a zone opens the secret
/// passage card for everyone, only on a success; players never see the zone or the trigger.
#[tokio::test]
async fn a_trigger_reveals_a_secret_through_the_server() {
    let h = Harness::default().await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let mira = h.join_player(&created, "Mira").await;
    let mut gm_ws = h.connect(created.session_id, &gm.token).await;
    let mut mira_ws = h.connect(created.session_id, &mira.token).await;
    gm_ws.snapshot().await;
    mira_ws.snapshot().await;

    let srd = {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/system-srd5");
        let bytes = dnd_plugin::pack_directory(&path).unwrap();
        let package =
            dnd_plugin::read_package(&bytes, dnd_plugin::PackageLimits::default()).unwrap();
        let uploaded = h
            .http
            .post(h.url(&format!("/api/sessions/{}/assets", created.session_id)))
            .bearer_auth(&gm.token)
            .header("x-asset-sha256", &package.sha256)
            .header("x-asset-kind", "plugin")
            .body(bytes)
            .send()
            .await
            .unwrap();
        assert_eq!(uploaded.status(), 204);
        package.to_dto()
    };
    let (hero, token, zone, board, node, trigger) = (
        CharacterId(v7(0x60)),
        TokenId(v7(0x61)),
        ZoneId(v7(0x62)),
        BoardId(v7(0x63)),
        BoardNodeId(v7(0x64)),
        TriggerId(v7(0x65)),
    );
    let setup = [
        (
            Intent::InstallPlugin {
                plugin: Box::new(srd),
            },
            None,
        ),
        (
            Intent::SetSystemPlugin {
                id: Some("srd5".into()),
            },
            None,
        ),
        (
            Intent::CreateCharacter {
                id: hero,
                character_kind: CharacterKind::Pc,
                name: "Mira".into(),
                owner: Some(mira.user_id),
                sheet_json: "{}".into(),
            },
            None,
        ),
        (
            Intent::CreateToken {
                id: token,
                map_id: MapId(v7(SHARED_MAP)),
                character_id: Some(hero),
                asset_id: None,
                name: "Mira".into(),
                x: 320,
                y: 320,
                rotation: 0.0,
                scale: 1.0,
                layer: TokenLayer::Tokens,
                visible: true,
                disposition: TokenDisposition::Ally,
            },
            None,
        ),
        (
            Intent::CreateZone {
                id: zone,
                map_id: MapId(v7(SHARED_MAP)),
                name: "Altar".into(),
                shape: ZoneShape::Rect {
                    x: 0,
                    y: 0,
                    width: 1600,
                    height: 1600,
                },
            },
            None,
        ),
        (
            Intent::CreateBoard {
                id: board,
                name: "Plot".into(),
            },
            None,
        ),
        (
            Intent::UpdateBoard {
                id: board,
                name: None,
                visible_to_players: Some(true),
            },
            Some(Version(1)),
        ),
        (
            Intent::CreateBoardNode {
                id: node,
                board_id: board,
                content: BoardNodeContent::Note {
                    markdown: "Secret passage".into(),
                },
                x: 0,
                y: 0,
                width: 3200,
                height: 1600,
                visibility: BoardVisibility::Gm,
            },
            None,
        ),
        (
            Intent::CreateTrigger {
                id: trigger,
                // Impossible first; made easy below.
                definition: secret_trigger(zone, node, "@total >= 100"),
            },
            None,
        ),
    ];
    for (intent, expected_version) in setup {
        let intent_id = IntentId::new_v7();
        gm_ws
            .send(ClientMessage::Intent(Box::new(IntentEnvelope {
                intent_id,
                expected_version,
                ts_ms: 0,
                intent: intent.clone(),
            })))
            .await;
        until_draining(&mut gm_ws, &mut mira_ws, |m| match m {
            ServerMessage::Accepted(a) if a.intent_id == intent_id => Some(()),
            ServerMessage::Rejected(r) if r.intent_id == intent_id => {
                panic!("{intent:?} rejected: {:?}", r.reason)
            }
            _ => None,
        })
        .await;
    }

    let roll = |n: u128| {
        ClientMessage::Intent(Box::new(IntentEnvelope {
            intent_id: IntentId(v7(0x70 + n)),
            expected_version: None,
            ts_ms: 0,
            intent: Intent::RollDice {
                id: ChatMessageId(v7(0x80 + n)),
                expression: "1d20 + @perception".into(),
                hidden: false,
                character_id: Some(hero),
                roll: Some("perception".into()),
            },
        }))
    };

    // A failed check: the roll, and nothing else.
    mira_ws.send(roll(0)).await;
    let batch = until_draining(&mut gm_ws, &mut mira_ws, |m| match m {
        ServerMessage::Events(b) if b.caused_by == Some(IntentId(v7(0x70))) => Some(b),
        _ => None,
    })
    .await;
    assert_eq!(batch.events.len(), 1, "{batch:?}");

    // Easier now: the next check opens the card.
    let update = IntentId::new_v7();
    gm_ws
        .send(ClientMessage::Intent(Box::new(IntentEnvelope {
            intent_id: update,
            expected_version: Some(Version(1)),
            ts_ms: 0,
            intent: Intent::UpdateTrigger {
                id: trigger,
                definition: secret_trigger(zone, node, "@total >= 1"),
            },
        })))
        .await;
    until_draining(&mut gm_ws, &mut mira_ws, |m| match m {
        ServerMessage::Accepted(a) if a.intent_id == update => Some(()),
        _ => None,
    })
    .await;
    mira_ws.send(roll(1)).await;
    let batch = until_draining(&mut gm_ws, &mut mira_ws, |m| match m {
        ServerMessage::Events(b) if b.caused_by == Some(IntentId(v7(0x71))) => Some(b),
        _ => None,
    })
    .await;
    assert!(
        batch
            .events
            .iter()
            .any(|e| matches!(e, Event::TriggerFired { .. })),
        "{batch:?}"
    );

    // The player is sent a fresh view: the card is open, no zone or trigger in sight.
    let view = until_draining(&mut mira_ws, &mut gm_ws, |m| match m {
        ServerMessage::Snapshot(s) if s.board_nodes.iter().any(|n| n.id == node) => Some(*s),
        _ => None,
    })
    .await;
    assert_eq!(
        view.board_nodes
            .iter()
            .find(|n| n.id == node)
            .map(|n| n.visibility),
        Some(BoardVisibility::Players)
    );
    assert!(view.zones.is_empty() && view.triggers.is_empty());
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn gm_ordinary_messages_keep_the_configured_transport_limit() {
    let h = Harness::start(Limits {
        max_message_bytes: 512,
        ..relaxed()
    })
    .await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let mut ws = h.connect(created.session_id, &gm.token).await;
    ws.snapshot().await;
    // Valid JSON, but not a plugin installation. The wider GM transport must not bypass this bound.
    let message = Envelope::new(MessageId::new_v7(), 0, ClientMessage::Ping);
    let mut text = serde_json::to_string(&message).unwrap();
    text.push_str(&" ".repeat(1024));
    ws.send_raw(text).await;
    assert_eq!(ws.closed().await, "message_too_large");
    h.server.stop().await.unwrap();
}

// --- A4.2 / ADR-0053: a resync replays what was missed instead of a whole snapshot ---

/// Sends `Resync { last_seq }` and returns the next message (snapshot or events).
async fn resync(ws: &mut Ws, last_seq: Seq) -> ServerMessage {
    ws.send(ClientMessage::Resync { last_seq }).await;
    ws.next().await
}

#[tokio::test]
async fn resync_replays_the_missed_events_as_one_contiguous_batch() {
    let h = Harness::start(relaxed()).await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let mut gm_ws = h.connect(created.session_id, &gm.token).await;
    let start = gm_ws.snapshot().await.seq;

    for n in 0..3u128 {
        let id = gm_ws
            .intent(Intent::CreateMap {
                id: MapId(v7(0x40a0 + n)),
                name: format!("Map {n}"),
                description: String::new(),
                background_asset_id: None,
                width: 4000,
                height: 3000,
                grid: Grid::default(),
                visible_to_players: true,
            })
            .await;
        until(&mut gm_ws, |m| match m {
            ServerMessage::Accepted(a) if a.intent_id == id => Some(()),
            _ => None,
        })
        .await;
    }

    // A fresh connection starts with a snapshot; the resync then asks from the old seq.
    let mira = h.join_player(&created, "Mira").await;
    let mut player = h.connect(created.session_id, &mira.token).await;
    let snapshot = player.snapshot().await;
    let expected = snapshot.seq;

    let Some(ServerMessage::Events(delta)) = Some(resync(&mut player, start).await) else {
        panic!("expected a delta, got a snapshot");
    };
    assert_eq!(
        delta.seq,
        start.next(),
        "the batch starts where the client stopped"
    );
    assert_eq!(delta.last_seq(), expected, "and reaches the current state");
    assert!(
        delta.events.len() as i64 >= 3,
        "every missed event is replayed: {delta:?}"
    );
    // The player's view is filtered: nothing of the maps is hidden from players here, but the
    // batch must still be a batch of events, not a placeholder for everything.
    assert!(
        delta
            .events
            .iter()
            .filter(|e| matches!(e, Event::MapCreated { .. }))
            .count()
            >= 3
    );
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn resync_without_usable_history_sends_a_snapshot() {
    let h = Harness::start(relaxed()).await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let mut gm_ws = h.connect(created.session_id, &gm.token).await;
    let id = gm_ws
        .intent(Intent::CreateMap {
            id: MapId(v7(0x40b0)),
            name: "Later".into(),
            description: String::new(),
            background_asset_id: None,
            width: 4000,
            height: 3000,
            grid: Grid::default(),
            visible_to_players: true,
        })
        .await;
    until(&mut gm_ws, |m| match m {
        ServerMessage::Accepted(a) if a.intent_id == id => Some(()),
        _ => None,
    })
    .await;

    // A second connection has no pending broadcasts: its next message is the resync answer.
    let mut fresh = h.connect(created.session_id, &gm.token).await;
    fresh.snapshot().await;
    // Zero means "I have nothing": the server cannot replay from the start of time.
    assert!(matches!(
        resync(&mut fresh, Seq(0)).await,
        ServerMessage::Snapshot(_)
    ));
    // A sequence from the future is not a delta either.
    assert!(matches!(
        resync(&mut fresh, Seq(1_000_000)).await,
        ServerMessage::Snapshot(_)
    ));
    h.server.stop().await.unwrap();
}

#[tokio::test]
async fn a_visibility_change_between_resync_ends_falls_back_to_a_snapshot() {
    let h = Harness::start(relaxed()).await;
    let created = h.create().await;
    let gm = h.join_gm(&created).await;
    let mut gm_ws = h.connect(created.session_id, &gm.token).await;
    let before = gm_ws.snapshot().await.seq;

    // A map that is hidden, then revealed: the players' view changes shape, which a patch
    // cannot express (ADR-0022), so the resync must answer with a view instead of a delta.
    let map = MapId(v7(0x40c0));
    let create = gm_ws
        .intent(Intent::CreateMap {
            id: map,
            name: "Secret".into(),
            description: String::new(),
            background_asset_id: None,
            width: 4000,
            height: 3000,
            grid: Grid::default(),
            visible_to_players: false,
        })
        .await;
    until(&mut gm_ws, |m| match m {
        ServerMessage::Accepted(a) if a.intent_id == create => Some(()),
        _ => None,
    })
    .await;
    let update = IntentId::new_v7();
    gm_ws
        .send(ClientMessage::Intent(Box::new(IntentEnvelope {
            intent_id: update,
            expected_version: Some(Version(1)),
            ts_ms: 0,
            intent: Intent::UpdateMap {
                id: map,
                name: None,
                description: None,
                grid: None,
                visible_to_players: Some(true),
            },
        })))
        .await;
    until(&mut gm_ws, |m| match m {
        ServerMessage::Accepted(a) if a.intent_id == update => Some(()),
        _ => None,
    })
    .await;

    // The player connects after the change, so nothing is pending on its socket.
    let mira = h.join_player(&created, "Mira").await;
    let mut player = h.connect(created.session_id, &mira.token).await;
    let snap = player.snapshot().await;
    let answer = resync(&mut player, before).await;
    assert!(
        matches!(answer, ServerMessage::Snapshot(_)),
        "from {before} to {}: {answer:?}",
        snap.seq
    );
    h.server.stop().await.unwrap();
}
