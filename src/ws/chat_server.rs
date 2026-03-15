use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, broadcast};
use uuid::Uuid;

use crate::ws::messages::WsOutgoing;

/// Sender handle for a connected session
#[derive(Clone)]
pub struct SessionSender {
    pub tx: broadcast::Sender<String>,
    pub user_id: Uuid,
    pub role: String,
}

/// Central chat server managing all WebSocket connections
#[derive(Clone)]
pub struct ChatServer {
    /// Map of user_id -> session sender
    sessions: Arc<Mutex<HashMap<Uuid, SessionSender>>>,
    /// Map of chat_id -> set of user_ids subscribed to that chat
    chat_rooms: Arc<Mutex<HashMap<Uuid, Vec<Uuid>>>>,
}

impl ChatServer {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            chat_rooms: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Register a new session
    pub async fn register(&self, user_id: Uuid, role: String) -> broadcast::Receiver<String> {
        let (tx, rx) = broadcast::channel(256);
        let session = SessionSender { tx, user_id, role };
        self.sessions.lock().await.insert(user_id, session);
        log::info!("Session registered: {}", user_id);
        rx
    }

    /// Unregister a session
    pub async fn unregister(&self, user_id: &Uuid) {
        self.sessions.lock().await.remove(user_id);
        // Remove from all chat rooms
        let mut rooms = self.chat_rooms.lock().await;
        for members in rooms.values_mut() {
            members.retain(|id| id != user_id);
        }
        log::info!("Session unregistered: {}", user_id);
    }

    /// Subscribe a user to a chat room
    pub async fn join_chat(&self, chat_id: Uuid, user_id: Uuid) {
        let mut rooms = self.chat_rooms.lock().await;
        let members = rooms.entry(chat_id).or_insert_with(Vec::new);
        if !members.contains(&user_id) {
            members.push(user_id);
        }
        log::info!("User {} joined chat {}", user_id, chat_id);
    }

    /// Send a message to all members of a chat room
    pub async fn broadcast_to_chat(&self, chat_id: &Uuid, msg: &WsOutgoing, exclude_sender: Option<&Uuid>) {
        let json = match serde_json::to_string(msg) {
            Ok(j) => j,
            Err(e) => {
                log::error!("Failed to serialize message: {}", e);
                return;
            }
        };

        let rooms = self.chat_rooms.lock().await;
        if let Some(members) = rooms.get(chat_id) {
            let sessions = self.sessions.lock().await;
            for member_id in members {
                if let Some(exclude) = exclude_sender {
                    if member_id == exclude {
                        continue;
                    }
                }
                if let Some(session) = sessions.get(member_id) {
                    let _ = session.tx.send(json.clone());
                }
            }
        }
    }

    /// Send a message to all members of a chat room (including sender)
    pub async fn broadcast_to_chat_all(&self, chat_id: &Uuid, msg: &WsOutgoing) {
        self.broadcast_to_chat(chat_id, msg, None).await;
    }

    /// Send a message directly to a specific user
    pub async fn send_to_user(&self, user_id: &Uuid, msg: &WsOutgoing) {
        let json = match serde_json::to_string(msg) {
            Ok(j) => j,
            Err(e) => {
                log::error!("Failed to serialize message: {}", e);
                return;
            }
        };

        let sessions = self.sessions.lock().await;
        if let Some(session) = sessions.get(user_id) {
            let _ = session.tx.send(json);
        }
    }

    /// Notify all operators about a new unassigned chat
    pub async fn notify_operators(&self, msg: &WsOutgoing) {
        let json = match serde_json::to_string(msg) {
            Ok(j) => j,
            Err(e) => {
                log::error!("Failed to serialize message: {}", e);
                return;
            }
        };

        let sessions = self.sessions.lock().await;
        for session in sessions.values() {
            if session.role == "operator" {
                let _ = session.tx.send(json.clone());
            }
        }
    }
}
