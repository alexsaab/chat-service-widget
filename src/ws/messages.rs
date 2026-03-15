use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Incoming WebSocket messages from clients
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum WsIncoming {
    /// Send a chat message
    #[serde(rename = "send_message")]
    SendMessage {
        chat_id: Uuid,
        content: Option<String>,
        file_url: Option<String>,
        file_name: Option<String>,
    },
    /// Typing indicator
    #[serde(rename = "typing")]
    Typing {
        chat_id: Uuid,
        is_typing: bool,
    },
    /// Join a specific chat room
    #[serde(rename = "join_chat")]
    JoinChat {
        chat_id: Uuid,
    },
    /// Request to assign operator to a chat
    #[serde(rename = "assign_operator")]
    AssignOperator {
        chat_id: Uuid,
    },
}

/// Outgoing WebSocket messages to clients
#[derive(Debug, Serialize, Clone)]
#[serde(tag = "type")]
pub enum WsOutgoing {
    /// New message received
    #[serde(rename = "new_message")]
    NewMessage {
        id: Uuid,
        chat_id: Uuid,
        sender_type: String,
        sender_id: Uuid,
        sender_name: String,
        sender_avatar: Option<String>,
        content: Option<String>,
        file_url: Option<String>,
        file_name: Option<String>,
        created_at: String,
    },
    /// Typing indicator
    #[serde(rename = "typing")]
    Typing {
        chat_id: Uuid,
        sender_id: Uuid,
        sender_name: String,
        is_typing: bool,
    },
    /// Operator assigned to chat
    #[serde(rename = "chat_assigned")]
    ChatAssigned {
        chat_id: Uuid,
        operator_id: Uuid,
        operator_name: String,
        operator_avatar: Option<String>,
    },
    /// Error message
    #[serde(rename = "error")]
    Error {
        message: String,
    },
    /// Chat list update notification
    #[serde(rename = "chat_update")]
    ChatUpdate {
        chat_id: Uuid,
        status: String,
    },
}
