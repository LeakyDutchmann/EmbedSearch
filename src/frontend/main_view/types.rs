use crate::backend::types::{ChatId, TopicId, MessageId};
use crate::backend::protocol::types::ChatInfo;

#[derive(Debug, PartialEq, Eq, Hash, Clone)]
pub struct UiChat {
    pub id: ChatId,
    pub name: String,
    pub all_images: Option<usize>,
    pub topics: Option<Vec<UiTopic>>,
}

impl UiChat {
    pub fn from_info(info: ChatInfo) -> Self {
        let topics = {
            if let Some(t) = info.topics {
                let mut t_vec = Vec::new();
                for topic in t {
                    t_vec.push(UiTopic {
                        id: topic.id,
                        all_images: topic.all_images,
                        name: topic.name
                    });
                }
                Some(t_vec)
            } else {
                None
            }
        };
        
        UiChat {
            id: info.chat_id,
            name: info.name,
            all_images: info.all_images,
            topics,
        }
    }
}


pub struct Similarity(pub f32);


pub struct LoadedImage {
    pub img: egui::ColorImage,
    pub msg_id: MessageId,
    pub chat_id: ChatId,
}


#[derive(Debug, Eq, Hash, Clone)]
pub struct UiTopic {
    pub name: String,
    pub all_images: Option<i32>,
    pub id: TopicId
}

impl PartialEq for UiTopic {
    fn eq(&self, other: &Self) -> bool {
        if self.id == other.id {
            true
        } else {
            false
        }
    }
}

pub enum UiRow<'a> {
    Chat(&'a UiChat),
    Row(&'a UiChat, &'a Vec<UiTopic>)
}


pub static CHAT_ROW_HEIGHT: f32 = 50.0;


pub struct RowData {
    pub height: f32,
    pub count: usize,
}