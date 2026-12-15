use std::collections::HashMap;
use super::InitializeResponse;

use super::types::UiChat;
use crate::backend::types::ChatId;
use crate::frontend::main_view::types::UiTopic;

pub struct AppData {
    pub indexed_chats: HashMap<ChatId, UiChat>,
    pub available_chats: Vec<UiChat>,
    pub request_counts: Vec<ChatId>,
}

impl AppData {
    pub fn from_init(res: InitializeResponse) -> Self {
        let indexed_chats: HashMap<ChatId, UiChat> = res.indexed_chats.into_iter().map(|c| (c.chat_id.clone(), UiChat::from_info(c))).collect();
        let available_chats: Vec<UiChat> = res.available_chats.into_iter().map(|c| UiChat::from_info(c)).collect();
        AppData {
            indexed_chats,
            available_chats,
            request_counts: Vec::new(),
        }
    }
    pub fn is_chat_indexed(&self, chat: &UiChat) -> bool {
        self.indexed_chats.contains_key(&chat.id)
    }
    pub fn is_topic_indexed(&self, chat: &UiChat, topic: &UiTopic) -> bool{
        if let Some(chat) = self.indexed_chats.get(&chat.id) {
            if let Some(topics) = &chat.topics {
                topics.contains(topic)
            } else {
                return false;
            }
        } else {
            return false;
        }
    }
}