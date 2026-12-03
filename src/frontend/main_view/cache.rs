use egui::TextureHandle;
use std::collections::HashMap;
use crate::frontend::main_view::types::Similarity;

use super::{ChatId, MessageId};


pub struct AppCache {
    pub images: HashMap<(ChatId, MessageId), (TextureHandle, Similarity)>
}

impl AppCache {
    pub fn init() -> Self {
        AppCache {
            images: HashMap::new(),
        }
    }
}