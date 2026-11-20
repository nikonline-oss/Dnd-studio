//! View for remote play.

use std::collections::VecDeque;

use dnd_game_core::{GameState, evolve_all};

use dnd_protocol::{
    AssetUsage, CHAT_SNAPSHOT_LEN, ChatMessageDto, Event, EventBatch, Seq, Snapshot, SoundDto,
};

use crate::local_server::now_ms;

/// The players' copy of the game kept from snapshots and batches, so `get_snapshot` answers
/// at once.
#[derive(Debug)]
pub(super) struct View {
    pub(super) state: GameState,
    pub(super) seq: Seq,
    pub(super) chat: Vec<ChatMessageDto>,
    // Recent one-shots have no GameState row. Keep their MIME through resync and in-flight fetches.
    sound_mimes: VecDeque<(String, &'static str)>,
}

const MAX_SOUND_MIMES: usize = 256;

/// Never echo server-provided MIME strings into response headers.
fn audio_mime(mime: &str) -> Option<&'static str> {
    match mime {
        "audio/mpeg" => Some("audio/mpeg"),
        "audio/ogg" => Some("audio/ogg"),
        "audio/wav" => Some("audio/wav"),
        "audio/flac" => Some("audio/flac"),
        "audio/mp4" => Some("audio/mp4"),
        "audio/webm" => Some("audio/webm"),
        _ => None,
    }
}

impl View {
    pub(super) fn from_snapshot(snapshot: &Snapshot) -> Self {
        let mut view = Self {
            state: GameState::from_snapshot(snapshot.clone()),
            seq: snapshot.seq,
            chat: snapshot.chat.clone(),
            sound_mimes: VecDeque::new(),
        };
        for sound in &snapshot.sounds {
            view.remember_sound(sound);
        }
        view
    }

    pub(super) fn replace_snapshot(&mut self, snapshot: &Snapshot) {
        self.state = GameState::from_snapshot(snapshot.clone());
        self.seq = snapshot.seq;
        self.chat = snapshot.chat.clone();
        for sound in &snapshot.sounds {
            self.remember_sound(sound);
        }
    }

    fn remember_sound(&mut self, sound: &SoundDto) {
        if !dnd_assets::is_sha256_hex(&sound.sha256) {
            return;
        }
        let Some(mime) = audio_mime(&sound.mime) else {
            return;
        };
        self.sound_mimes.retain(|(sha, _)| sha != &sound.sha256);
        if self.sound_mimes.len() >= MAX_SOUND_MIMES {
            self.sound_mimes.pop_front();
        }
        self.sound_mimes.push_back((sound.sha256.clone(), mime));
    }

    pub(super) fn asset_mime(&self, sha256: &str) -> &'static str {
        if !dnd_assets::is_sha256_hex(sha256) {
            return "image/webp";
        }
        self.state
            .assets
            .values()
            .filter(|a| a.usage == AssetUsage::Audio && a.sha256 == sha256)
            .find_map(|a| audio_mime(&a.mime))
            .or_else(|| {
                self.state
                    .playlists
                    .values()
                    .flat_map(|p| &p.tracks)
                    .filter(|t| t.sha256 == sha256)
                    .find_map(|t| audio_mime(&t.mime))
            })
            // Retained music must remain resolvable even after many transient sound effects.
            .or_else(|| {
                self.state
                    .sounds
                    .values()
                    .filter(|s| s.sha256 == sha256)
                    .find_map(|s| audio_mime(&s.mime))
            })
            .or_else(|| {
                self.sound_mimes
                    .iter()
                    .find(|(sha, _)| sha == sha256)
                    .map(|(_, mime)| *mime)
            })
            .unwrap_or("image/webp")
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        let mut snapshot = self.state.to_snapshot(self.seq);
        snapshot.chat = self.chat.clone();
        snapshot
    }
}

/// Applies a batch to the view; `true` on a gap (the caller asks for a snapshot).
pub(super) fn apply(view: &mut View, batch: &EventBatch) -> bool {
    let last = batch.last_seq();
    if last <= view.seq {
        return false;
    }
    if batch.seq.0 != view.seq.0 + 1 {
        return true;
    }
    evolve_all(&mut view.state, &batch.events);
    for event in &batch.events {
        if let Event::SoundPlayed { sound } = event {
            view.remember_sound(sound);
        }
        if let Event::ChatMessagePosted { message } = event {
            view.chat.push(ChatMessageDto {
                at_ms: message.at_ms.or(Some(now_ms())),
                ..message.clone()
            });
        }
    }
    let excess = view.chat.len().saturating_sub(CHAT_SNAPSHOT_LEN);
    view.chat.drain(..excess);
    view.seq = last;
    false
}

#[cfg(test)]
#[path = "../remote_audio_tests.rs"]
mod audio_tests;
