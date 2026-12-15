
use anyhow::anyhow;
use crate::backend::{
    self, 
    reporter::BackendEvent,
    workingchat::{ChatContents, Topic},
    types::CounterType,
};
use grammers_client::{Client, client::PasswordToken, media::Media};
use grammers_session::{storages::SqliteSession, types::PeerKind};
use grammers_mtsender::SenderPool;
use image::DynamicImage;
use std::path::Path;
use std::sync::Arc;
use grammers_client::client::LoginToken;
use grammers_client::peer::{Peer, User};
use grammers_client::SignInError;
use tl::types::Channel;
use tl::enums::Chat as TlChat;
use grammers_session::types::PeerRef;
use backend::workingchat::{Chat, WorkingChat};
use std::collections::HashMap;
use backend::types::{ChatId, PendingImage, MessageId, TopicId};



use grammers_tl_types::{self as tl, functions::messages};
use tl::enums::messages::Messages;
use backend::reporter::{Reporter, fraction};


pub struct TelegramClient {
    pub client: Client,
    pub reporter: Reporter,
    peers: HashMap<ChatId, (PeerRef, IsForum)>
}


struct IsForum(bool);


impl TelegramClient {
    pub async fn intialize(session_path: impl AsRef<Path>, telegram_api_id: i32, logger_tx: tokio::sync::mpsc::Sender<BackendEvent>) -> anyhow::Result<Self> {
        let session = Arc::new(SqliteSession::open(session_path).await?);
        let pool = SenderPool::new(Arc::clone(&session), telegram_api_id);
        let client = Client::new(pool.handle);

        tokio::spawn(async move {
            let result = pool.runner.run().await;
            println!("Telegram's SenderPoolRunner finished: {:?}", result);
        });

        Ok(TelegramClient {
            client,
            peers: HashMap::new(),
            reporter: Reporter {
                tx: logger_tx
            },
        })
    }
    pub async fn request_login_code(&self, api_hash: String, phone: String) -> anyhow::Result<LoginToken> {
        let token = self.client.request_login_code(&phone, &api_hash).await?;
        Ok(token)
    }
    pub async fn sign_in(&self, code: &str, token: &LoginToken) -> anyhow::Result<User, SignInError> {
        let user = self.client.sign_in(token, code).await?;
        Ok(user)
    }
    pub async fn sign_in_2fa(&self, password: &str, token: PasswordToken) -> anyhow::Result<()> {
        let user = self.client.check_password(token, password).await?;
        Ok(())
    }
    pub async fn is_authorized(&self) -> anyhow::Result<bool> {
        let bool = self.client.is_authorized().await?;
        Ok(bool)
    }
    pub async fn get_available_chats(&mut self) -> anyhow::Result<Vec<Chat>> {
        let mut chats: Vec<Chat> = Vec::new();

        let mut dialogs = self.client.iter_dialogs();
        while let Some(dialog) = dialogs.next().await? {
            
            let peer = dialog.peer();
            let peer_ref = match peer.to_ref().await {
                Ok(Some(p_r)) => p_r,
                _ => {return Err(anyhow!("Failed to get peer reference"))}
            };
            
            let topics = {
                match peer {
                    Peer::Group(g) => {
                        if g.is_megagroup() {
                            match &g.raw {
                                TlChat::Channel(ch) => {  
                                    if ch.forum {
                                        let tps = self.get_topics(&peer_ref).await?;
                                        Some(tps)
                                    } else {
                                        None
                                    }
                                },
                                _ => {
                                    None
                                }
                            }
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            };
            let is_forum = {
                if let Some(topics) = &topics {
                    IsForum(true)
                } else {
                    IsForum(false)
                }
            };
            
            let id = ChatId::from_peer_ref(peer_ref.clone())?;
            
            self.peers.insert(id.clone(), (peer_ref.clone(), is_forum));
            
            chats.push(Chat {
                chat_id: id,
                peer_ref,
                all_images: None,
                name: peer.name().unwrap_or("Unknown").to_string(),
                topics,
            });
            
        }
        Ok(chats)
    }
    pub async fn get_topics(&self, peer_ref: &PeerRef) -> anyhow::Result<Vec<Topic>> {
        let peer: tl::enums::InputPeer = peer_ref.into();

        let topics = self.client.invoke(
            &tl::functions::messages::GetForumTopics {
                peer: peer,
                offset_date: 0,
                offset_id: 0,
                offset_topic: 0,
                limit: 100,
                q: None,
            }
        ).await?;
        
        match topics {
            tl::enums::messages::ForumTopics::Topics(t) => {
                let mut f_topics = Vec::new();
                for topic in t.topics {
                    match topic {
                        tl::enums::ForumTopic::Topic(top) => {
                            let id = TopicId{ id: top.id as i64};
                            
                            let t = Topic {
                                name: top.title,
                                all_images: None,
                                id,
                            };
                            
                            
                            f_topics.push(t);
                        },
                        _ => {
                            continue;
                        }
                    }
                }
                return Ok(f_topics);
            }
        }
    }
    pub async fn get_unindexed_images(&mut self, chat: &WorkingChat) -> anyhow::Result<Vec<PendingImage>> {
        let mut to_retry: Vec<(i32, Option<TopicId>)> = Vec::new();
        let mut images = Vec::new();
        let mut bytes = Vec::new();
        let (mut missing, mut not_photo, mut failed) = (0, 0, 0);
        match &chat.contents {
            ChatContents::Images(indexed_images) => {
                let mut messages = self.client.iter_messages(chat.peer_ref);
                let total = messages.total().await?;
                let mut last = tokio::time::Instant::now();
                let mut photos = Vec::new();
                let mut scanned = 0usize;
                
                loop {
                    if scanned == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                        last = tokio::time::Instant::now();
                        let progress = fraction(scanned, total);
                        self.reporter.log(
                            BackendEvent::Progress {
                                progress,
                                message: format!("Scanning {}: found {} photos", chat.name, photos.len()) 
                            }
                        ).await;
                    }
                    
                    match messages.next().await {
                         Ok(Some(msg)) => {
                             scanned += 1;
                             let Some(Media::Photo(photo)) = msg.media() else {
                                 continue 
                             };  
                             let msg_id = MessageId{id: msg.id()};
                             if indexed_images.contains_key(&msg_id) {
                                 continue;
                             }
                             photos.push((msg_id, photo));
                         },
                         Ok(None) => {
                             break;
                         }
                         Err(e) => {
                             self.reporter.log(BackendEvent::Error(format!("Error occured while iterating over messages: {}", e))).await;
                             break;
                         }
                    }
                }
                let mut last = tokio::time::Instant::now();
                let total = photos.len();
                let mut done = 0;
                for (msg_id, photo) in photos.into_iter() {
                    done += 1;
                    if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                        let progress = fraction(done, total);
                        self.reporter.log(BackendEvent::Progress {
                            progress, message: format!("Downloading: {}/{}", done, total)
                        }).await;
                        last = tokio::time::Instant::now();
                    }
                    let mut download = self.client.iter_download(&photo);
                    bytes.clear();
                    let mut ok = true;
                    
                    loop {
                        match download.next().await {
                            Ok(Some(ch)) => {
                                bytes.extend(ch);
                            },
                            Ok(None) => {
                                break;
                            }
                            Err(e) => {
                                self.reporter.log(BackendEvent::Error(format!("Error occured while loading message {}", e))).await;
                                to_retry.push((msg_id.id.clone(), None));
                                ok = false;
                                failed += 1;
                                break
                            }
                        }
                    }

                    if !ok {
                        continue;
                    }

                    let img = match image::load_from_memory(&bytes) {
                        Ok(img) => img,
                        Err(e) => {
                            self.reporter.log(BackendEvent::Error(format!("Failed to load image from memory {}", e))).await;
                            failed += 1;
                            continue;
                        }
                    };
                    
                    images.push(PendingImage {
                        img,
                        msg_id,
                        topic_id: None,
                    });
                }
                self.reporter.log(BackendEvent::Log(format!("Found {} new photos", images.len()))).await;
            }, 
            ChatContents::Topics(topics) => {
                
                let mut bytes = Vec::new();

                for (topic_id, topic) in topics {
                    missing = 0;
                    failed = 0;
                    not_photo = 0;

                    let before = images.len();
                    
                    self.reporter.log(BackendEvent::Log(format!("Topic {}: {} already indexed", topic.name, topic.indexed_images.len()))).await;
                    let peer = chat.peer_ref;
                    let mut ids = vec![];
                    let mut offset_id = 0;

                    let mut total = 0;
                    let mut done = 0;
                    let mut attempt = 0;

                    loop {
                        let (page, new_total) = match self.fetch_page_mtproto(offset_id, &peer, &topic_id).await {
                            Ok(page) => page,
                            Err(e) => {
                                self.reporter.log(BackendEvent::Error(format!("Failed to fetch MTPROTO page {}", e))).await;
                                attempt += 1;
                                if attempt >= 3 {
                                    self.reporter.log(BackendEvent::Error(format!("Giving up on topic {}: scan incomplete", topic.name))).await;
                                    break;
                                }
                                tokio::time::sleep(tokio::time::Duration::from_secs(attempt)).await;
                                continue;
                            }
                        }; 
                        
                        done += page.len();
                        
                        if total != new_total {
                            total = new_total
                        }
                        
                        for msg in page.iter() {
                            ids.push(msg.id);
                        }
                        let Some(new_offset) = page.iter().map(|m| m.id).min() else {
                            break;
                        };
                        offset_id = new_offset;
                        
                        let progress = fraction(done, total as usize);
                        self.reporter.log(BackendEvent::Progress {
                            progress, message: format!("Fetching messages: {}/{}", done, total )
                        }).await;
                        
                    }

                    
                    let total = ids.len();
                    ids.retain(|id| !topic.indexed_images.contains_key(&MessageId {id: id.clone()}));

                    self.reporter.log(BackendEvent::Log(format!("All messages inside {}/{}: {total}", chat.name, topic.name))).await;

                    let total = ids.len();
                    let mut done = 0;
                    let mut last = tokio::time::Instant::now();
                    
                    self.reporter.log(BackendEvent::Progress {
                        progress: 0.01,
                        message: format!("Downloading images: {}/{}", 0, total) 
                    }).await;
                    
                    for chunk in ids.chunks(100) {
                        let messages = match self.client.get_messages_by_id(peer.clone(), &chunk).await {
                            Ok(msgs) => msgs,
                            Err(e) => {
                                self.reporter.log(BackendEvent::Error(format!("Failed to get messages by id {}", e))).await;
                                failed += chunk.len();
                                let mut to_insert = Vec::new();
                                for id in chunk {
                                    to_insert.push((id.clone(), Some(topic_id.clone())));
                                }
                                to_retry.extend(to_insert);
                                done += chunk.len();
                                continue;
                            }
                        };

                        for (id, opt) in chunk.iter().zip(messages) {
                            done += 1;
                            if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                                let progress = fraction(done, total);
                                self.reporter.log(BackendEvent::Progress {
                                    progress, message: format!("Downloading images: {}/{}", done, total) 
                                }).await;
                                last = tokio::time::Instant::now();
                            }
                                
                            let Some(msg) = opt else {
                                missing += 1;
                                continue;
                            };

                            let msg_id = MessageId{id: msg.id()};

                            let Some(Media::Photo(photo)) = msg.media() else {
                                not_photo += 1;
                                continue;
                            };
                            
                            bytes.clear();
                            
                            let mut download = self.client.iter_download(&photo);

                            let mut ok = true;
                            loop {
                                match download.next().await {
                                    Ok(Some(ch)) => {
                                        bytes.extend(ch);
                                    },
                                    Ok(None) => {
                                        break
                                    },
                                    Err(e) => {
                                       self.reporter.log(BackendEvent::Error(format!("Error occured while downloading message {}", e))).await;
                                       to_retry.push((msg.id(), Some(topic_id.clone())));
                                       ok = false;
                                       break;
                                    }
                                }
                            }
                            
                            if !ok {
                                failed += 1;
                                continue;
                            }
                            
                            let img = match image::load_from_memory(&bytes) {
                                Ok(img) => {img},
                                Err(e) => {
                                    self.reporter.log(BackendEvent::Error(format!("Error occured while loading image from memory: {}", e))).await;
                                    failed += 1;
                                    continue;
                                },
                            };
                            
                            images.push(PendingImage {
                                img,
                                msg_id,
                                topic_id: Some(topic_id.clone())
                            });     
                        }
                    }

                    let indexed = images.len() - before;
                    self.reporter.log(BackendEvent::Log(format!("Indexed {} images from topic {}", indexed, chat.name.clone() + "/" + &topic.name))).await;
                    self.reporter.log(BackendEvent::Error(format!("Missing: {}, failed: {}, Not photo: {}", missing, failed, not_photo))).await;
                }
                
            }
        } 
        let retries = vec![0, 1, 3, 10];   
        
        for (i, delay) in retries.into_iter().enumerate() {
            
            if to_retry.is_empty() {
                break;
            }
            if delay > 0 {
                tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
            }
            self.reporter.log(BackendEvent::Log(format!("Retrying to download {} images (attempt: {})", to_retry.len(), i + 1))).await;
            
            let topic_of: HashMap<i32, Option<TopicId>> = to_retry.iter().cloned().collect();
            let ids: Vec<i32> = to_retry.drain(..).map(|(id, _)| id.clone()).collect();

            let total = ids.len();
            let mut last = tokio::time::Instant::now();
            let mut done = 0;
            self.reporter.log(BackendEvent::Progress { 
                progress: 0.01,
                message: format!("Retrying to download images: {}/{}", done, total), 
            }).await; 
            for chunk in ids.chunks(100) {
                let messages = match self.client.get_messages_by_id(chat.peer_ref.clone(), &chunk).await {
                    Ok(msgs) => msgs,
                    Err(e) => {
                        to_retry.extend(chunk.iter().map(|id| (*id, topic_of[id].clone())));
                        done += chunk.len();
                        self.reporter.log(BackendEvent::Error(format!("Failed to get messages by id {}", e))).await;
                        continue;
                    }
                };

                for (id, opt) in chunk.iter().zip(messages) {
                    done += 1;
                    
                    if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                        last = tokio::time::Instant::now();
                        let progress = fraction(done, total);
                        self.reporter.log(BackendEvent::Progress { 
                            progress,
                            message: format!("Retrying to download images: {}/{}", done, total)
                        }).await;
                    }
                    
                    let Some(msg) = opt else {
                        continue;
                    }; 

                    let msg_id = MessageId { 
                        id: msg.id() 
                    };
                    
                    let Some(Media::Photo(photo)) = msg.media() else {
                        continue;
                    };
                    
                    let mut download = self.client.iter_download(&photo);
                    bytes.clear();

                    let mut ok = true;
                    loop {
                        match download.next().await {
                            Ok(Some(ch)) => {
                                bytes.extend(ch)
                            },
                            Ok(None) => {
                                break;
                            },
                            Err(e) => {
                                self.reporter.log(BackendEvent::Error(format!("Erorr occured while retrying to load image: {}", e))).await;
                                to_retry.push((*id, topic_of[id].clone()));
                                ok = false;
                                break;
                            }
                        }
                    }

                    if !ok {
                        continue;
                    }

                    let img = match image::load_from_memory(&bytes) {
                        Ok(img) => img,
                        Err(e) => {
                            failed += 1;
                            self.reporter.log(BackendEvent::Error(format!("Failed while retrying to load image: {}", e))).await;
                            continue;
                        }
                    };

                    images.push(PendingImage {
                        img,
                        msg_id,
                        topic_id: topic_of[id].clone()
                    });     
                   
                }
            }
        }
        
        if !to_retry.is_empty() {
            self.reporter.log(BackendEvent::Error(format!("Gave up retrying on {} messages", to_retry.len()))).await;
        }
        
        Ok(images)
    }
    pub async fn fetch_page_mtproto(&self, offset_id: i32, peer: &PeerRef, topic_id: &TopicId) -> anyhow::Result<(Vec<tl::types::Message>, i32)> {
        let messages = self.client.invoke(&tl::functions::messages::Search{
            q: String::new(),
            peer: peer.into(),
            filter: tl::enums::MessagesFilter::InputMessagesFilterPhotos,
            top_msg_id: Some(topic_id.id as i32),
            offset_id,
            add_offset: 0,
            limit: 100,
            max_id: 0,
            min_id: 0,
            hash: 0,
            from_id: None,
            saved_peer_id: None,
            saved_reaction: None,
            max_date: 0,
            min_date: 0,
        }).await?;
        
        let mut msg_vec = vec![];
        let mut total = 0;
        match messages {
            Messages::Messages(m) => {
                println!("Got Messages::Messages");
                for m in m.messages {
                    match m {
                        tl::enums::Message::Message(msg) => {
                            msg_vec.push(msg)
                        }
                        _ => {
                            continue;
                        }
                    }
                }
            }, 
            Messages::ChannelMessages(m) => {
                total = m.count;
                for m in m.messages {
                    match m {
                        tl::enums::Message::Message(msg) => {
                            msg_vec.push(msg);
                        },
                        _ => {
                            continue
                        }
                    }
                }
            }
            Messages::NotModified(m) => {
                println!("Got {} Messages::NotModified", m.count);
            },
            Messages::Slice(m) => {
                println!("Got slice with {} messages", m.count);
                total = m.count;
                for m in m.messages {
                    match m {
                        tl::enums::Message::Message(msg) => {
                            msg_vec.push(msg);
                        },
                        _ => {
                            continue
                        }
                    }
                }
            }
        }
        Ok((msg_vec, total))
    }
    pub async fn download_images(&mut self, peer_ref: PeerRef, msg_ids: &[MessageId] ) -> anyhow::Result<HashMap<MessageId, DynamicImage>> {
        let mut to_retry = Vec::new();
        
        let mut images: HashMap<MessageId, DynamicImage> = HashMap::new();
        let message_ids: Vec<i32> = msg_ids.iter().map(|s| s.id).collect();
        
        let messages = self.client.get_messages_by_id(peer_ref, &message_ids).await?;
        
        self.reporter.log(BackendEvent::Progress {
            progress: 0.0,
            message: format!("Downloading images.."),
        }).await;
        
        let count = message_ids.len() - messages.len();

        let mut bytes: Vec<u8> = Vec::new();

        let mut done = 0;
        let total = msg_ids.len();
        let mut last = tokio::time::Instant::now();
        let mut missing = 0;
        for opt in messages {
            done += 1;
            if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                let progress = fraction(done, total);
                last = tokio::time::Instant::now();
                self.reporter.log(BackendEvent::Progress {
                    progress, 
                    message: format!("Downloading images: {}/{}", done, total) 
                }).await;
            }
            
            let Some(msg) = opt else {
                missing += 1;
                continue;
            };
            
            let Some(media) = msg.media() else {
                continue;
            };

            let id = msg.id();
            
            bytes.clear();
            match media {
                Media::Photo(photo) => {
                    let mut download = self.client.iter_download(&photo);

                    let mut ok = true;
                    loop {
                        match download.next().await {
                            Ok(Some(chunk)) => {
                                bytes.extend(chunk);
                            },
                            Ok(None) => break,
                            Err(e) => {
                                self.reporter.log(BackendEvent::Error(format!("Failed to download image: {}", e))).await;
                                to_retry.push(id);
                                ok = false;
                                break;
                            }
                        }
                    }
                    
                    if !ok {
                        continue;
                    }
                    
                    let img = match image::load_from_memory(&bytes) {
                        Ok(img) => img,
                        Err(e) => {
                            self.reporter.log(BackendEvent::Error(format!("Error ocured while loading image from memory: {}", e))).await;
                            continue;
                        }
                    };
                    images.insert(MessageId { id }, img);
                },
                _ => {
                    continue;
                }
            }
        }
        
        let attempts = vec![0, 1, 3, 10];
        for delay in attempts {
            
            if to_retry.is_empty() {
                break;
            }
            if delay > 0 {
                tokio::time::sleep(tokio::time::Duration::from_secs(delay)).await;
            }
            self.reporter.log(BackendEvent::Log(format!("Retrying to download {} images after {} seconds delay", to_retry.len(), delay))).await;

            let ids: Vec<i32> = to_retry.drain(..).collect();
            let total = ids.len();
            let messages = match self.client.get_messages_by_id(peer_ref, &ids).await {
                Ok(msgs) => msgs,
                Err(e) => {
                    self.reporter.log(BackendEvent::Error(format!("Failed to get messages by their ids: {}", e))).await;
                    to_retry = ids;
                    continue;
                }
            };
            
            let mut bytes: Vec<u8> = Vec::new();
            let mut done = 0;
            
            for opt in messages {
                done += 1;
                if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                    let progress = fraction(done, total);
                    last = tokio::time::Instant::now();
                    self.reporter.log(BackendEvent::Progress {
                        progress, 
                        message: format!("Retrying to download images: {}/{}", done, total) 
                    }).await;
                }

                let Some(msg) = opt else {
                    missing += 1;
                    continue;
                };
                
                let Some(Media::Photo(photo)) = msg.media() else {
                    continue;
                };
    
                let id = msg.id();
                
                bytes.clear();
                let mut download = self.client.iter_download(&photo);

                let mut ok = true;
                loop {
                    match download.next().await {
                        Ok(Some(chunk)) => {
                            bytes.extend(chunk);
                        },
                        Ok(None) => break,
                        Err(e) => {
                            self.reporter.log(BackendEvent::Error(format!("Failed to download image: {}", e))).await;
                            to_retry.push(id);
                            ok = false;
                            break;
                        }
                    }
                }
                
                if !ok {
                    continue;
                }
                
                let img = match image::load_from_memory(&bytes) {
                    Ok(img) => img,
                    Err(e) => {
                        self.reporter.log(BackendEvent::Error(format!("Error occurred while loading image from memory: {}", e))).await;
                        continue;
                    }
                };
                
                images.insert(MessageId { id }, img);
            }
        }
        self.reporter.log(BackendEvent::Log(format!("Missing images: {}", missing))).await;
        Ok(images)
    }
    pub async fn photo_count(&self, id: ChatId) -> anyhow::Result<CounterType> {
        let Some((peer_ref, is_forum)) = self.peers.get(&id) else {
            return Err(anyhow!("Failed to get photos count for chat: CHAT PEER NOT FOUND"))
        };
        
        if is_forum.0 {
            let topics = self.get_topics(peer_ref).await?;
            
            let mut counters = Vec::new();
            
            for topic in topics {
                let res = self.client
                    .invoke(&tl::functions::messages::GetSearchCounters {
                        peer: peer_ref.into(),          // tl::enums::InputPeer
                        saved_peer_id: None,
                        top_msg_id: Some(topic.id.id as i32),
                        filters: vec![tl::enums::MessagesFilter::InputMessagesFilterPhotos],
                }).await?;
                let tl::enums::messages::SearchCounter::Counter(c) = &res[0];
                counters.push((topic.id.clone(), c.count));
            }
            
            Ok(CounterType::Many(counters))
        } else {
            let res = self.client
                .invoke(&tl::functions::messages::GetSearchCounters {
                    peer: peer_ref.into(),          // tl::enums::InputPeer
                    saved_peer_id: None,
                    top_msg_id: None,
                    filters: vec![tl::enums::MessagesFilter::InputMessagesFilterPhotos],
            }).await?;
            let tl::enums::messages::SearchCounter::Counter(c) = &res[0];
            Ok(CounterType::Single(c.count))
        }
    }
}


