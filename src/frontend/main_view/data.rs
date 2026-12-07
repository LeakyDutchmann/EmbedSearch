use std::collections::HashSet;
use super::InitializeResponse;

use super::types::UiChat;
use crate::backend::types::ChatId;

pub struct AppData {
    pub indexed_chats: HashSet<UiChat>,
    pub available_chats: Vec<UiChat>,
    pub request_counts: Vec<ChatId>,
}

impl AppData {
    pub fn from_init(res: InitializeResponse) -> Self {
        let indexed_chats: HashSet<UiChat> = res.indexed_chats.into_iter().map(|c| UiChat::from_info(c)).collect();
        let available_chats: Vec<UiChat> = res.available_chats.into_iter().map(|c| UiChat::from_info(c)).collect();
        AppData {
            indexed_chats,
            available_chats,
            request_counts: Vec::new(),
        }
    }
    pub fn is_chat_indexed(&self, chat: &UiChat) -> bool {
        self.indexed_chats.contains(chat)
    }
}