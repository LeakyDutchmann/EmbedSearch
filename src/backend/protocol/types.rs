use crate::backend;
use backend::types::{ChatId, CounterType};
use backend::workingchat::Topic;

use tokio::sync::oneshot;


pub struct ChatInfo {
    pub chat_id: ChatId,
    pub name: String,
    pub all_images: Option<usize>,
    pub topics: Option<Vec<Topic>>
}


pub struct Counter {
    pub id: ChatId,
    pub counter: CounterType,
}


pub struct InitializeResponse {
    pub indexed_chats: Vec<ChatInfo>,
    pub available_chats: Vec<ChatInfo>,
}


#[derive(Debug)]
pub struct Pending<T, E = anyhow::Error> {
    pub receiver: oneshot::Receiver<anyhow::Result<T, E>>,
}

impl<T, E: std::fmt::Display> Pending<T, E> {
    pub fn try_take(&mut self) -> Option<anyhow::Result<T, E>> {
        if let Ok(val) = self.receiver.try_recv() {
            match val {
                Ok(v) => return Some(Ok(v)),
                Err(e) => {
                    println!("Backend operation failed: {}", e);
                    return Some(Err(e));
                }
            }
        }
        None
    }
}