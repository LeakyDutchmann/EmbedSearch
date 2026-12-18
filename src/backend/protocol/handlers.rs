use crate::backend;
use crate::frontend;
use crate::frontend::main_view::types::LoadedImage;

use super::types::{ChatInfo, InitializeResponse, Counter};

use backend::search::{SearchEngine, SearchResult};
use backend::workingchat::{Chat};
use backend::types::{ChatId, TopicId, MessageId};

use frontend::main_view::selection::SearchSource;
use frontend::main_view::upload::UploadedImage;

use std::collections::{HashMap, HashSet};
use anyhow::anyhow;

pub async fn refresh_app_data(engine: &mut SearchEngine) -> anyhow::Result<InitializeResponse> {
    let w_chats = engine.get_working_chats();
    let mut chat_info = Vec::new();
    
    for chat in w_chats {
        chat_info.push(ChatInfo {
            chat_id: chat.chat_id,
            name: chat.name,
            all_images: chat.all_images,
            topics: chat.topics
        })
    }

    let all_chats = engine.get_available_chats().await?;
    let mut a_chats = Vec::new();
    
    for chat in all_chats {
        a_chats.push(ChatInfo {
            chat_id: chat.chat_id,
            name: chat.name,
            all_images: chat.all_images,
            topics: chat.topics
        })
    }
    
    Ok(InitializeResponse {
        indexed_chats: chat_info,
        available_chats: a_chats,
    })
}

pub async fn set_working_chats(engine: &mut SearchEngine, chats: HashMap<ChatId, Option<HashSet<TopicId>>>) -> anyhow::Result<()> {
    let available = engine.get_available_chats().await?;
    let mut selected: Vec<Chat> = available.into_iter()
        .filter(|c| chats.contains_key(&c.chat_id))
        .collect();
    for c in selected.iter_mut() {
        if let Some(Some(s_topics)) = chats.get(&c.chat_id) {
            if let Some(a_topics) = &mut c.topics {
                a_topics.retain(|t| s_topics.contains(&t.id));
            }
        }
    }
    engine.set_working_chats(selected);
    Ok(())
}

pub async fn initialize_app_data(engine: &mut SearchEngine) -> anyhow::Result<InitializeResponse> {
    engine.restore_environment().await?;
    
    engine.load_indexed().await?;

    let w_chats = engine.get_working_chats();
    let mut chat_info = Vec::new();
    for chat in w_chats {
        chat_info.push(ChatInfo {
            chat_id: chat.chat_id,
            name: chat.name,
            all_images: chat.all_images,
            topics: chat.topics,
        })
    }

    let all_chats = engine.get_available_chats().await?;
    let mut a_chats = Vec::new();
    for chat in all_chats {
        a_chats.push(ChatInfo {
            chat_id: chat.chat_id,
            all_images: chat.all_images,
            name: chat.name,
            topics: chat.topics,
        })
    }
    
    Ok(InitializeResponse {
        indexed_chats: chat_info,
        available_chats: a_chats,
    })
}

pub async fn search_image(engine: &mut SearchEngine, source: SearchSource, img: UploadedImage) -> anyhow::Result<Vec<SearchResult>> {
    let (chat_id, topic_id) = match source {
        SearchSource::Chat(id) => {
            (id, None)
        },
        SearchSource::Topic(chat_id, topic_id ) => {
            (chat_id, Some(topic_id))
        }
        SearchSource::None => {
            return Err(anyhow!("No search source specified"))
        }
    };
    
    let Some(rgb) = image::RgbaImage::from_raw(img.width, img.height, img.raw) else {
        return Err(anyhow!("Failed to convert raw image into rgb format"));
    };
    
    let img = image::DynamicImage::ImageRgba8(
        rgb
    );
    let res = engine.search_image(img, chat_id, topic_id).await;

    res
}

pub async fn get_images(engine: &mut SearchEngine, images: Vec<SearchResult>) -> anyhow::Result<Vec<LoadedImage>> {
    let mut loaded = Vec::new();

    let mut sorted: HashMap<ChatId, Vec<MessageId>> = HashMap::new();
    for image in images {
        if let Some(vec) = sorted.get_mut(&image.chat_id) {
            vec.push(image.msg_id);
        } else {
            let mut vec = Vec::new();
            vec.push(image.msg_id);
            sorted.insert(image.chat_id, vec);
        }
    }

    for (chat_id, msgs) in sorted.into_iter() {
        let res = engine.get_images(chat_id.clone(), &msgs).await;
        match res {
            Ok(imgs) => {
                for (id, img) in imgs.into_iter() {
                    let rgba = img.to_rgba8();
                    let w = rgba.width();
                    let h = rgba.height();
                    let rgba_raw = rgba.clone().into_raw();

                    
                    let gui_img = egui::ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        &rgba_raw
                    );

                    
                    loaded.push(
                        LoadedImage {
                            img: gui_img,
                            msg_id: id,
                            chat_id: chat_id.clone(),
                        }
                    )    
    
                }
            }, 
            Err(e) => {
                //this will doom whole function just because of one error. Might want to change that later on
                return Err(e);
            }
        }
    }
    Ok(loaded)
}

pub async fn fetch_counters(engine: &mut SearchEngine, source: Vec<ChatId>) -> anyhow::Result<Vec<Counter>> {
    let mut counters = Vec::new();
    for id in source {
        let counter = engine.photo_count(id.clone()).await?;
        
        counters.push(Counter {id, counter});
    }
    Ok(counters)
} 

pub async fn copy_outgoing_image(source: egui::ColorImage) -> anyhow::Result<()> {
    let mut clipboard = arboard::Clipboard::new()?;
    let bytes = source.as_raw();
    
    let data = arboard::ImageData {
        bytes: std::borrow::Cow::from(bytes),
        width: source.width(),
        height: source.height(),
    };
    
    clipboard.set_image(data)?;
    println!("Inserted");
    Ok(())
}