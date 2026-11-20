//! Storage adapter for chat.

use dnd_protocol::{ChatKind, ChatMessageDto, ChatMessageId, DiceRollDto, SystemMessage, UserId};
use sqlx::SqliteConnection;

use crate::codec::{enum_from_str, enum_to_str, opt_uuid_from_str, uuid_from_str};
use crate::error::DbResult;

pub(in crate::campaign) async fn insert_chat_message(
    conn: &mut SqliteConnection,
    m: &ChatMessageDto,
    at_ms: i64,
) -> DbResult<()> {
    let stored = StoredChatMessage::from_message(m, at_ms)?;
    sqlx::query(
        "INSERT INTO chat_messages (id, sender_user_id, kind, body, created_at, sender_name, \
         visibility, related_characters) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&stored.id)
    .bind(&stored.sender_user_id)
    .bind(&stored.kind)
    .bind(&stored.body)
    .bind(stored.created_at)
    .bind(&stored.sender_name)
    .bind(&stored.visibility)
    .bind(&stored.related_characters)
    .execute(&mut *conn)
    .await?;
    if let Some(roll) = &m.roll {
        sqlx::query(
            "INSERT INTO dice_rolls (id, user_id, expression, result, total, chat_message_id, \
             created_at, user_name) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&stored.id)
        .bind(&stored.sender_user_id)
        .bind(&roll.expression)
        .bind(&stored.result)
        .bind(roll.total)
        .bind(&stored.id)
        .bind(stored.created_at)
        .bind(&stored.sender_name)
        .execute(conn)
        .await?;
    }
    Ok(())
}

/// A chat row with its optional joined dice result. System text lives in body as JSON.
#[derive(sqlx::FromRow)]
pub(in crate::campaign) struct StoredChatMessage {
    id: String,
    sender_user_id: Option<String>,
    kind: String,
    body: String,
    created_at: i64,
    sender_name: String,
    visibility: String,
    related_characters: String,
    result: Option<String>,
}

impl StoredChatMessage {
    fn from_message(message: &ChatMessageDto, at_ms: i64) -> DbResult<Self> {
        Ok(Self {
            id: message.id.to_string(),
            sender_user_id: message.sender.map(|user| user.to_string()),
            kind: enum_to_str(&message.kind)?,
            body: match &message.system {
                Some(system) => serde_json::to_string(system)?,
                None => message.body.clone(),
            },
            created_at: at_ms,
            sender_name: message.sender_name.clone(),
            visibility: enum_to_str(&message.visibility)?,
            related_characters: serde_json::to_string(&message.related_characters)?,
            result: message
                .roll
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?,
        })
    }

    pub(in crate::campaign) fn into_message(self) -> DbResult<ChatMessageDto> {
        let kind = enum_from_str("chat_messages.kind", &self.kind)?;
        let (body, system) = if kind == ChatKind::System {
            (
                String::new(),
                Some(serde_json::from_str::<SystemMessage>(&self.body)?),
            )
        } else {
            (self.body, None)
        };
        Ok(ChatMessageDto {
            id: ChatMessageId(uuid_from_str("chat_messages.id", &self.id)?),
            kind,
            sender: opt_uuid_from_str("chat_messages.sender_user_id", self.sender_user_id)?
                .map(UserId),
            sender_name: self.sender_name,
            related_characters: serde_json::from_str(&self.related_characters)?,
            body,
            roll: self
                .result
                .map(|json| serde_json::from_str::<DiceRollDto>(&json))
                .transpose()?,
            system,
            visibility: enum_from_str("chat_messages.visibility", &self.visibility)?,
            at_ms: Some(self.created_at),
        })
    }
}
