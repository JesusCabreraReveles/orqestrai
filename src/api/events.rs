use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::broadcast::{self, Receiver, Sender};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEvent {
    pub event_type: String, // e.g. "story_updated", "story_created", "decision_added", "tokens_logged"
    pub payload: serde_json::Value,
}

#[derive(Clone)]
pub struct EventBroadcaster {
    sender: Arc<Sender<AppEvent>>,
}

impl EventBroadcaster {
    pub fn new() -> Self {
        let (sender, _) = broadcast::channel(100);
        Self {
            sender: Arc::new(sender),
        }
    }

    pub fn subscribe(&self) -> Receiver<AppEvent> {
        self.sender.subscribe()
    }

    pub fn broadcast(&self, event: AppEvent) {
        let _ = self.sender.send(event);
    }
}
