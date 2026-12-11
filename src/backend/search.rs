use crate::backend::{
    self, 
    database::Database,
    embedding::{DbIndexedImage, Embedder, IndexedImage},
    reporter::{BackendEvent, Reporter, fraction}, 
    telegram::TelegramClient,
    types::{ChatId, DecodedImage, MessageId, TopicId, AppSideAuthError}, 
    utils::{app_root, model_path},
    workingchat::{Chat, ChatContents, Topic, WorkingChat, WorkingTopic},
};

use anyhow::anyhow;
use grammers_client::{SignInError, client::{LoginToken, PasswordToken}};
use image::DynamicImage;
use std::{collections::HashMap, fmt::format};
use rfd::AsyncFileDialog;

#[derive(Clone)]
pub struct SearchResult {
    pub chat_id: ChatId,
    pub msg_id: MessageId,
    pub similarity: f32,
}

pub struct SearchEngine {
    embedder: Embedder,
    telegram_client: TelegramClient,
    database: Database,
    working_chats: HashMap<ChatId, WorkingChat>,
    login_token: Option<LoginToken>,
    password_token: Option<PasswordToken>,
    reporter: Reporter,
}

impl SearchEngine {
    pub async fn initialize(logger_tx: tokio::sync::mpsc::Sender<BackendEvent>) -> anyhow::Result<Self>{
        dotenvy::dotenv().ok(); 

        let api_id: i32 = std::env::var("TELEGRAM_API_ID").ok()
            .or(option_env!("TELEGRAM_API_ID").map(String::from))   // compiled in at build time
            .ok_or_else(|| anyhow!("TELEGRAM_API_ID is not set"))?
            .parse()?;
        
        let root = app_root()?;
        let embedder = backend::embedding::Embedder::initialize(model_path(), logger_tx.clone())?;
        let telegram_client = TelegramClient::intialize(root.join("session/session.db"), api_id, logger_tx.clone()).await?;
        let database = Database::initialize(root.join("data/database.db"), logger_tx.clone()).await?;

        Ok(SearchEngine {
            embedder,
            telegram_client,
            working_chats: HashMap::new(),
            database,
            login_token: None,
            password_token: None,
            reporter: Reporter { tx: logger_tx },
        })
    }
    pub async fn restore_environment(&mut self) -> anyhow::Result<()>{
        let scopes = self.database.get_indexed_scopes().await?;

        for mut chat in self.telegram_client.get_available_chats().await? {
            let Some(topic_ids) = scopes.get(&chat.chat_id) else {continue};
            if let Some(topics) = &mut chat.topics {
                topics.retain(|t| topic_ids.contains(&t.id));
            }
            self.working_chats.insert(chat.chat_id.clone(), WorkingChat::from_chat(chat));
        }
        
        Ok(())
    }
    pub async fn request_login_code(&mut self, phone: String) -> anyhow::Result<()> {
        dotenvy::dotenv().ok(); 
        
        let api_hash = std::env::var("TELEGRAM_API_HASH").ok()
            .or(option_env!("TELEGRAM_API_HASH").map(String::from))   // compiled in at build time
            .ok_or_else(|| anyhow!("TELEGRAM_API_HASH is not set"))?
            .parse()?;

        let token = self.telegram_client.request_login_code(api_hash, phone).await?;
        self.login_token = Some(token);
        Ok(())
    }
    pub async fn sign_in(&mut self, code: &str) -> anyhow::Result<(), AppSideAuthError> {
        let token = &self.login_token.take().ok_or(AppSideAuthError::Other("No login token found".to_string()))?;
        let _user = match self.telegram_client.sign_in(code, token).await {
            Ok(user) => user,
            Err(SignInError::PasswordRequired(token)) => {
                self.password_token = Some(token);
                return Err(AppSideAuthError::PasswordRequired);
            },
            Err(SignInError::SignUpRequired) => {
                return Err(AppSideAuthError::SignInRequired);
            },
            Err(e) => {
                return Err(AppSideAuthError::Other(e.to_string()));
            }
        };
        Ok(())
    }
    pub async fn sign_in_2fa(&mut self, password: &str) -> anyhow::Result<()> {
        let token = self.password_token.take().ok_or(anyhow!("No password token found"))?;
        let user = self.telegram_client.sign_in_2fa(password, token).await;
        Ok(())
    }
    pub async fn is_authorized(&self) -> anyhow::Result<bool> {
        let bool = self.telegram_client.is_authorized().await?;
        Ok(bool)
    }

    pub async fn get_available_chats(&mut self) -> anyhow::Result<Vec<Chat>> {
        self.telegram_client.get_available_chats().await
    }
    pub fn get_working_chats(&self) -> Vec<Chat> {
        let mut chats = Vec::new();
        
        for (id, chat) in self.working_chats.iter() {
            let topics = match &chat.contents {
                ChatContents::Topics(t) => {
                    Some(t.iter().map(|(k, v)| Topic::from_key_val(&k, &v)).collect::<Vec<Topic>>())
                },
                _ => {
                    None
                }
            };
            let chat = Chat {
                name: chat.name.clone(),
                chat_id: id.clone(),
                all_images: None,
                peer_ref: chat.peer_ref,
                topics,
            };
            chats.push(chat);
        }
        chats
    }
    pub fn set_working_chats(&mut self, mut chats: Vec<Chat>) {
        while let Some(chat) = chats.pop() {
            if let Some(w_chat) = self.working_chats.get_mut(&chat.chat_id) {
                match &mut w_chat.contents {
                    ChatContents::Images(_) => {
                        continue;
                    },
                    ChatContents::Topics(w_topics) => {
                        if let Some(topics) = chat.topics {
                            for topic in topics {
                                if !w_topics.contains_key(&topic.id) {
                                    let id = topic.id.clone();
                                    w_topics.insert(id, WorkingTopic::from_topic(&topic));
                                }
                            }
                        }
                    }
                }
            } else {
                self.working_chats.insert(chat.chat_id.clone(), WorkingChat::from_chat(chat));
            }
        }
    }
    pub async fn load_indexed(&mut self) -> anyhow::Result<()> {
        let indexed = self.database.load_indexed().await?;

        for img in indexed {
            if let Some(chat) = self.working_chats.get_mut(&img.chat_id) {
                match &mut chat.contents {
                    ChatContents::Images(map) => {
                        map.insert(img.msg_id, IndexedImage {embedding: img.embedding});
                    },
                    ChatContents::Topics(topics) => {
                        let Some(t_id) = img.topic_id else {
                            continue;
                        };
                        if let Some(topic) = topics.get_mut(&t_id) {
                            topic.indexed_images.insert(img.msg_id, IndexedImage {embedding: img.embedding});
                        }
                    }
                }
                
            }
        }
        
        Ok(())
    }
    pub async fn update_chats(&mut self) -> anyhow::Result<()> {
        self.reporter.log(BackendEvent::Log(format!("Updating chats"))).await;
        let ids: Vec<ChatId> = self.working_chats.iter().map(|(k, _)| k.clone()).collect();
        self.index_chats(ids).await?;
        Ok(())
    }
    pub async fn index_chats(&mut self, ids: Vec<ChatId>) -> anyhow::Result<()> {
        self.reporter.log(BackendEvent::Started).await;
        let start = tokio::time::Instant::now();
        for (chat_id, chat) in &mut self.working_chats {
            self.reporter.log(BackendEvent::Log(format!("Indexing {}", chat.name))).await;
            let start = tokio::time::Instant::now();
            if !ids.contains(&chat_id) {
                // println!("Skipped chat: {}", chat.name);
                continue;
            }
            let images = self.telegram_client.get_unindexed_images(chat).await?;
            self.reporter.log(BackendEvent::Log(format!("Succesfully uploaded {} unindexed images", images.len()))).await;
            let raw_indexed = self.embedder.index_images(images).await?;
            let mut indexed = Vec::new();
            for raw in raw_indexed {
                indexed.push( DbIndexedImage {
                    chat_id: chat_id.clone(),
                    msg_id: raw.msg_id,
                    embedding: raw.embedding,
                    topic_id: raw.topic_id
                });
            }
            self.database.save_indexed(&indexed).await?;
            for img in indexed {
                match &mut chat.contents {
                    ChatContents::Images(indexed_images) => {
                        indexed_images.insert(img.msg_id.clone(), IndexedImage { embedding: img.embedding });
                    }, 
                    ChatContents::Topics(topics) => {
                        let Some(t_id) = img.topic_id else {
                            continue
                        };
                        if let Some(topic) = topics.get_mut(&t_id) {
                            topic.indexed_images.insert(img.msg_id.clone(), IndexedImage { embedding: img.embedding });
                        }
                    }
                }
            }

            self.reporter.log(BackendEvent::Log(format!("Finished indexing chat {} in {:?}", chat.name, start.elapsed()))).await;
        }
        self.reporter.log(BackendEvent::Log(format!("Finished whole indexing in {:?}", start.elapsed()))).await;
        self.reporter.log(BackendEvent::Finished).await;
        Ok(())
    }
    pub async fn search_image(&mut self, img: DynamicImage, chat_id: ChatId, topic_id: Option<TopicId>) -> anyhow::Result<Vec<SearchResult>> {
        self.reporter.log(BackendEvent::Started).await;
        let embeddding = self.embedder.create_embedding(img)?;
        
        let Some(working_chat) = self.working_chats.get(&chat_id) else {
            return Err(anyhow!("Failed to search image: CHAT NOT FOUND"))
        };
        
        let mut result = Vec::new();
        let mut last = tokio::time::Instant::now();
        
        match &working_chat.contents {
            ChatContents::Images(indexed_images) => {
                let mut done = 0;
                let mut total = indexed_images.len();
                
                for (msg_id, indexed) in indexed_images {
                    done += 1;
                    if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                        let progress = fraction(done, total);
                        last = tokio::time::Instant::now();
                        self.reporter.log(BackendEvent::Progress {
                            progress, 
                            message: format!("Comparing images: {}/{}", done, total) 
                        }).await;
                    }
                    let similarity = cosine_similarity(&embeddding, &indexed.embedding);
                    result.push(SearchResult {
                        chat_id: chat_id.clone(),
                        msg_id: msg_id.clone(),
                        similarity 
                    });
                }
        
                result.sort_by(|a, b| {
                    b.similarity
                        .partial_cmp(&a.similarity)
                        .unwrap()
                });
        
                // result.retain(|a| a.similarity > 0.5);
        
                
            },
            ChatContents::Topics(topics) => {
                let Some(t_id) = topic_id else {
                    return Err(anyhow::anyhow!("Forum topic not found"));
                };
                if let Some(topic) = topics.get(&t_id) {
                    let mut done = 0;
                    let total = topic.indexed_images.len();
                    
                    for (msg_id, indexed) in &topic.indexed_images {
                        
                        done += 1;
                        if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                            let progress = fraction(done, total);
                            last = tokio::time::Instant::now();
                            self.reporter.log(BackendEvent::Progress {
                                progress, 
                                message: format!("Comparing images: {}/{}", done, total) 
                            }).await;
                        }
                        
                        let similarity = cosine_similarity(&embeddding, &indexed.embedding);
                        result.push(SearchResult {
                            chat_id: chat_id.clone(),
                            msg_id: msg_id.clone(),
                            similarity 
                        });
                    }
            
                    result.sort_by(|a, b| {
                        b.similarity
                            .partial_cmp(&a.similarity)
                            .unwrap()
                    });
            
                    // result.retain(|a| a.similarity > 0.5);
                }
            }
        }
        self.reporter.log(BackendEvent::Finished).await;
        Ok(result)
    }
    pub async fn get_images(&mut self, chat_id: ChatId, msg_ids: &[MessageId]) -> anyhow::Result<HashMap<MessageId, DynamicImage>> {
        let Some(working_chat) = self.working_chats.get(&chat_id) else { 
            return Err(anyhow!("Failed to upload image. CHAT NOT FOUND"))
        };
        self.reporter.log(BackendEvent::Started).await;
        let images = self.telegram_client.download_images(working_chat.peer_ref.clone(), msg_ids).await?;
        self.reporter.log(BackendEvent::Finished).await;
        Ok(images)
    }
    ///This function returns raw rgba image, so then GUI converts it then into Egui's format
    pub async fn upload_image(&self) -> anyhow::Result<DecodedImage> {
        let opt = AsyncFileDialog::new().pick_file().await;
        
        let Some(file) = opt else {
            return Err(anyhow!("Failed to pick a file!"));
        };

        let data = file.read().await;
        let image = image::load_from_memory(&data)?;
        let rgba = image.to_rgba8();
        let raw = rgba.clone().into_raw();
        
        let decoded = DecodedImage {
            width: rgba.width(),
            height: rgba.height(),
            rgba: raw,
        };
        
        Ok(decoded)
    }
    pub async fn photo_count(&self, id: ChatId) -> anyhow::Result<i32> {
        self.telegram_client.photo_count(id).await
    }
}

fn cosine_similarity(emb_1: &[f32], emb_2: &[f32]) -> f32 {
    let dot: f32 = emb_1.iter()
        .zip(emb_2)
        .map(|(x, y)| x * y)
        .sum();

    let norm_1: f32 = emb_1.iter()
        .map(|x| x * x)
        .sum::<f32>()
        .sqrt();

    let norm_2: f32 = emb_2.iter()
        .map(|y| y * y)
        .sum::<f32>()
        .sqrt();

    dot / (norm_1 * norm_2)
}