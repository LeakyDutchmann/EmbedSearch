use std::any;

use anyhow::anyhow;
use egui::SizeHint::Height;
use tokio::task::JoinHandle;
use std::collections::{HashMap, HashSet};

use backend::search::{SearchEngine, SearchResult};
use crate::backend;
use crate::backend::reporter::BackendEvent;
use crate::backend::types::CounterType;
use crate::frontend::main_view::selection::SearchSource;
use crate::frontend::main_view::types::LoadedImage;
use crate::frontend::main_view::upload::UploadedImage;
use backend::types::{ChatId, TopicId, DecodedImage, MessageId, AppSideAuthError};
use backend::workingchat::{Chat, Topic};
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


pub struct BackEnd {
    sender: tokio::sync::mpsc::Sender<Request>,
}


pub enum Request {
    ReqLoginCode{
        phone: String,
        feedback: oneshot::Sender::<anyhow::Result<()>>,
    },
    SignIn{
        code: String,
        feedback: oneshot::Sender::<anyhow::Result<(), AppSideAuthError>>,
    },
    SignIn2FA {
        password: String,
        feedback: oneshot::Sender::<anyhow::Result<()>>,
    },
    IsAuthorized {
        feedback: oneshot::Sender<anyhow::Result<bool>>,
    },
    InitializeAppData {
        feedback: oneshot::Sender<anyhow::Result<InitializeResponse>>
    },
    RefreshAppData {
        feedback: oneshot::Sender<anyhow::Result<InitializeResponse>>
    },
    UploadImage {
        feedback: oneshot::Sender<anyhow::Result<DecodedImage>>
    },
    GetChats,
    SetWorkingChats{chats: HashMap<ChatId, Option<HashSet<TopicId>>>, feedback: oneshot::Sender<anyhow::Result<()>>},
    LoadIndexed,
    IndexChats{feedback: oneshot::Sender<anyhow::Result<()>>, ids: Vec<ChatId>},
    UpdateChats{feedback: oneshot::Sender<anyhow::Result<()>>},
    SearchImage{feedback: oneshot::Sender<anyhow::Result<Vec<SearchResult>>>, source: SearchSource, img: UploadedImage},
    GetImages{feedback: oneshot::Sender<anyhow::Result<Vec<LoadedImage>>>, images: Vec<SearchResult>},
    FetchCounters{feedback: oneshot::Sender<anyhow::Result<Vec<Counter>>>, source: Vec<ChatId> },
    CopyOutgoingImage{feedback: oneshot::Sender<anyhow::Result<()>>, source: egui::ColorImage},
    
}

#[derive(Debug)]
pub struct Pending<T, E = anyhow::Error> {
    receiver: oneshot::Receiver<anyhow::Result<T, E>>,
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


impl BackEnd {
    pub fn initialize(logger_tx: tokio::sync::mpsc::Sender<BackendEvent>) -> Self {
        
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Request>(4096);

        let task = tokio::spawn(async move {
            let mut engine = SearchEngine::initialize(logger_tx).await.unwrap();
            
            while let Some(req) = rx.recv().await {
                match req {
                    Request::ReqLoginCode { phone, feedback} => {
                        let res = engine.request_login_code(phone).await;
                        
                        println!("request_login_code result: {:?}", res);
                        
                        feedback.send(res);
                        
                    },
                    Request::SignIn { code , feedback} => {
                        let res = engine.sign_in(&code).await;
                        feedback.send(res);
                    },
                    Request::SignIn2FA { password, feedback } => {
                        let res = engine.sign_in_2fa(&password).await;
                        feedback.send(res);
                    }   
                    Request::IsAuthorized{feedback} => {
                        let res = engine.is_authorized().await;
                        feedback.send(res);
                    },
                    Request::RefreshAppData { feedback } => {
                        let result: anyhow::Result<InitializeResponse> = async {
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
                        }.await;
                        feedback.send(result);
                        
                    },
                    Request::SetWorkingChats { chats, feedback } => {
                        let result: anyhow::Result<()> = async {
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
                        }.await;
                        feedback.send(result);
                    }, 
                    Request::IndexChats { feedback, ids} => {
                        let result = engine.index_chats(ids).await;
                        feedback.send(result);
                    },
                    Request::UpdateChats{ feedback} => {
                        let result = engine.update_chats().await;
                        feedback.send(result);
                    }
                    Request::InitializeAppData { feedback } => {
                        let result: anyhow::Result<InitializeResponse> = async {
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
                        }.await;
                        feedback.send(result);
                    }
                    Request::UploadImage { feedback } => {
                        let result = async {
                            let image = engine.upload_image().await;
                            image
                        }.await;
                        feedback.send(result);
                    },
                    Request::SearchImage { feedback, source, img } => {
                        let result = async {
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
                        }.await;
                        feedback.send(result);
                    },
                    Request::GetImages { feedback, images} => {
                        println!("received get_images request");
                        let result = async {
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
                        }.await;
                        println!("Sent get_images result");
                        feedback.send(result);
                    },
                    Request::FetchCounters { feedback, source } => {
                        let result = async {
                            let mut counters = Vec::new();
                            for id in source {
                                let counter = engine.photo_count(id.clone()).await?;
                                
                                counters.push(Counter {id, counter});
                            }
                            Ok(counters)
                        }.await;
                        feedback.send(result);
                        
                    },
                    Request::CopyOutgoingImage { feedback, source } => {
                        let result = async {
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
                        }.await;
                        
                        feedback.send(result);
                    }
                    _ => {
                        
                    }
                }
            }
        });

        BackEnd {sender: tx,}
    }
    pub fn is_authorized(&mut self) -> anyhow::Result<Pending<bool>>{
        let (rp_tx, rx) = tokio::sync::oneshot::channel();

        self.sender
            .try_send(Request::IsAuthorized { feedback: rp_tx })?;
        
        Ok(Pending { receiver: rx })
    }
    pub fn request_login_code(&self, phone: String) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::ReqLoginCode { phone, feedback: rp_tx})?;
        Ok(Pending{receiver: rx})
    }
    pub fn sign_in(&self, code: String) -> anyhow::Result<Pending<(), AppSideAuthError>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SignIn { code, feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn sign_in_2fa(&self, password: String) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SignIn2FA { password, feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn get_app_data(&self) -> anyhow::Result<Pending<InitializeResponse>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::RefreshAppData { feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn restore_environment(&self) -> anyhow::Result<Pending<InitializeResponse>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::InitializeAppData { feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn set_working_chats(&self, chats: HashMap<ChatId, Option<HashSet<TopicId>>>) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SetWorkingChats {feedback: rp_tx, chats: chats})?;
        Ok(Pending { receiver: rx })
    }
    pub fn index_chats(&self, ids: Vec<ChatId>) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::IndexChats{feedback: rp_tx, ids})?;
        Ok(Pending {receiver: rx })
    }
    pub fn update_chats(&self) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::UpdateChats { feedback: rp_tx })?;
        Ok(Pending {receiver: rx })
    }
    pub fn upload_image(&self) -> anyhow::Result<Pending<DecodedImage>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::UploadImage{feedback: rp_tx})?;
        Ok(Pending {receiver: rx })
    }
    pub fn search_image(&self, source: SearchSource, uploaded: UploadedImage) -> anyhow::Result<Pending<Vec<SearchResult>>>{
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SearchImage{feedback: rp_tx, source, img: uploaded})?;
        Ok(Pending {receiver: rx })
    }
    pub fn get_images(&self, images: Vec<SearchResult>) -> anyhow::Result<Pending<Vec<LoadedImage>>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::GetImages{feedback: rp_tx, images})?;
        println!("Sent get_images request");
        Ok(Pending {receiver: rx })
    }
    pub fn fetch_counters(&self, source: Vec<ChatId>) -> anyhow::Result<Pending<Vec<Counter>>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::FetchCounters { feedback: rp_tx, source })?;
        Ok(Pending {receiver: rx })
    }
    pub fn copy_outgoing(&self, img: egui::ColorImage) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::CopyOutgoingImage { feedback: rp_tx, source: img})?;
        Ok(Pending {receiver: rx })
    }
 }