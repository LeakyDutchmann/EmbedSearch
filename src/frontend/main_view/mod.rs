pub mod chats_panel;
pub mod add_chats;
pub mod data;
pub mod selection;
pub mod types;
pub mod cache;
pub mod enums;
pub mod upload;
pub mod results_panel;
pub mod logger;
pub mod search_modal;

use crate::backend::reporter::{BackendEvent, fraction};
use crate::backend::types::{ChatId, TopicId, MessageId, CounterType};
use crate::backend::protocol::{BackEnd, types::{Pending, InitializeResponse}};
use crate::backend::search::SearchResult;
use crate::frontend::main_view::logger::Log;
use crate::frontend::main_view::selection::SearchSource;
use super::task::drive;
use super::widgets::draw_avatar_placeholder;


use anyhow::anyhow;
use selection::Selection;
use data::AppData;
use enums::{UiModal, BackGroundTask};
use upload::UploadedImage;
use logger::Logger;
use cache::AppCache;
use std::collections::HashMap;
use std::fmt::format;
use egui::ColorImage;



pub struct MainScreen {
    app_data: AppData,
    selection: Selection,
    modal: UiModal,
    task: BackGroundTask,
    input: String,
    logger: Logger,
    outgoing_copy: Option<ColorImage>,
    uploaded_image: Option<UploadedImage>,
    search_results: Option<Vec<SearchResult>>,
    cache: AppCache,
}

impl MainScreen {
    pub fn from_init_resp(resp: InitializeResponse, receiver: tokio::sync::mpsc::Receiver<BackendEvent>) -> Self {
        let app_data = AppData::from_init(resp);
        MainScreen {
            app_data,
            selection: Selection::init(),
            modal: UiModal::None,
            task: BackGroundTask::None,
            input: String::new(),
            uploaded_image: None,
            outgoing_copy: None,
            search_results: None,
            logger: Logger::new(receiver),
            cache: AppCache::init()
        }
    }
    fn step(&mut self, backend: &BackEnd, ctx: &egui::Context) -> anyhow::Result<()> {
        match &mut self.task {
            BackGroundTask::AddingChats(p) => {
                if let Some(res) = drive(p, || backend.set_working_chats(self.selection.get_selected_chats())) {
                    res?;
                    
                    self.task = BackGroundTask::Refreshing(None);
                }
            },
            BackGroundTask::Refreshing(p) => {
                if let Some(init_r) = drive(p, || backend.get_app_data()) {
                    let data = AppData::from_init(init_r?);
                    self.app_data = data;
                    self.task = BackGroundTask::Indexing(None);
                }
            }
            BackGroundTask::Indexing(p) => {
                if let Some(res) = drive(p, || backend.index_chats(self.selection.get_selected_chats_vec())) {
                    res?;
                    self.selection.clear();
                    self.task = BackGroundTask::None;
                }
            },
            BackGroundTask::UpdatingChats(p) => {
                if let Some(res) = drive(p, || backend.update_chats()) {
                    res?;
                    self.task = BackGroundTask::None;
                }
            }
            BackGroundTask::UploadingImage(p) => {
                if let Some(res) = drive(p, || backend.upload_image()) {
                    let img = res?;
                    let gui_image = egui::ColorImage::from_rgba_unmultiplied(
                        [img.width as usize, img.height as usize],
                        &img.rgba
                    );
                    let texture = ctx.load_texture(
                        "UploadedImg",
                        gui_image,
                        egui::TextureOptions::default()
                    );
                    let uploaded = UploadedImage {
                        height: img.height,
                        width: img.width,
                        handle: texture,
                        raw: img.rgba
                    };
                    self.uploaded_image = Some(uploaded);
                    self.task = BackGroundTask::None;
                }
            },
            BackGroundTask::SearchingImage(p) => {
                let search_from = &self.selection.search_from;
                let Some(to_search) = &self.uploaded_image else {
                    return Err(anyhow!("No image uploaded. Upload image to search"))
                };
                
                if let Some(res) = drive(p, || backend.search_image(search_from.clone(), to_search.clone())) {
                    let vec = res?;
                    let mut best = 0.0;
                    for res in &vec {
                        if res.similarity > best {
                            best = res.similarity;
                        }
                    }
                    let line = format!("Got {} results", vec.len());
                    self.log(Log::Log{log: line, new: true});
                    let line = format!("Highest similarity: {}", best);
                    self.log(Log::Log{log: line, new: true});
                    self.search_results = Some(vec);
                    self.task = BackGroundTask::FetchingImages(None);
                }
            },
            BackGroundTask::FetchingImages(p) => {
                let images = {
                    if let Some(vec) = &self.search_results {
                        //fetching first 50 images. Once again, I will make it scale later
                    
                        let idx = {
                            let len = vec.len();
                            if len <= 50 {
                                len
                            } else {
                                50
                            }
                        };
                        vec[..idx].to_vec()
                        
                    } else {
                        return Err(anyhow!("Tried to fetch image from backend, whith no images searched"))
                    }
                };
                
                if let Some(res) = drive(p, || backend.get_images(images.clone())) {
                    let vec = res?;
                    let now = tokio::time::Instant::now();
                    self.cache.images.clear();
                    let mut similarities: HashMap<_, _> = images.iter().map(|r| ((r.chat_id.clone(), r.msg_id.clone()), types::Similarity(r.similarity)))
                        .collect();
                    for img in vec { 
                        let id = String::from("Img") + &img.chat_id.id.to_string() + &img.msg_id.id.to_string();
                        let texture = ctx.load_texture(
                            id,
                            img.img.clone(),
                            egui::TextureOptions::default()
                        );

                        if let Some(similarity) = similarities.remove(&(img.chat_id.clone(), img.msg_id.clone())) {
                            self.cache.images.insert((img.chat_id, img.msg_id), (texture, similarity, img.img));
                        }
                        
                    }
                    println!("Processed in {:?}", now.elapsed());
                    self.task = BackGroundTask::None;
                }
            },
            BackGroundTask::FetchingCounters(p) => {
                let to_request = self.app_data.request_counts.clone();
                if let Some(res) = drive(p, || backend.fetch_counters(to_request.clone())) {

                    self.app_data.request_counts.retain(|id| !to_request.contains(&id));
                    let vec = res?;
                    
                    for counter in vec {
                        for chat in &mut self.app_data.available_chats {
                            if chat.id == counter.id {
                                match &counter.counter {
                                    CounterType::Single(count) => {
                                        chat.all_images = Some(*count as usize);
                                    },
                                    CounterType::Many(counts) => {
                                        if let Some(topics) = &mut chat.topics {
                                            for t in topics {
                                                for (t_id, c) in counts {
                                                    if t_id == &t.id {
                                                        t.all_images = Some(*c)
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                
                            }
                        }
                    }
                   
                    self.task = BackGroundTask::None;
                }
            },
            BackGroundTask::CopyOutgoingImage(p) => {
                if self.outgoing_copy.is_some() {
                    let img = self.outgoing_copy.as_ref().unwrap();
                    if let Some(res) = drive(p, || backend.copy_outgoing(img.clone())) {
                        res?;
                        self.outgoing_copy = None;
                        self.task = BackGroundTask::None;
                    }
                } else {
                    self.task = BackGroundTask::None;
                }
                
            }
            BackGroundTask::None => {
                if !self.app_data.request_counts.is_empty() {
                    self.task = BackGroundTask::FetchingCounters(None);
                }

                if self.outgoing_copy.is_some() {
                    self.task = BackGroundTask::CopyOutgoingImage(None);
                    // ctx.copy_image(outgoing);
                }
            }
        }

        let pasted_img = ctx.input(|i| {
            i.events.iter().find_map(|event| {
                match event {
                    egui::Event::PasteImage(img) => {
                        Some(img.clone())
                    },
                    _ => {
                        None
                    }
                }
            }) 
        });
        
        if let Some(img) = pasted_img {
            let texture = ctx.load_texture("Uploaded", img.clone(), egui::TextureOptions::default());
            
            let uploaded = UploadedImage {
                handle: texture,
                width: img.width() as u32,
                height: img.height() as u32,
                raw: img.as_raw().to_vec(),
            };

            self.uploaded_image = Some(uploaded)
        }

        
        
        // ctx.output(|o| {
        //     for command in &o.commands {
        //         match command {
        //             egui::OutputCommand::CopyImage(img) => {
        //                 println!("Copy into clipboard")                    },
        //             _ => {
                        
        //             }
        //         }
        //     }
        // });
        
        Ok(())
    }
    pub fn update(&mut self, backend: &BackEnd, ctx: &egui::Context) {
        self.logger.pump_events();
        
        match self.step(backend, ctx) {
            Ok(_) => {
                
            },
            Err(e) => {
                println!("Error ocured: {}", e);
                self.task = BackGroundTask::None;
                self.log(Log::Error{err: e.to_string(), new: true});
            }
        }
    }
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        match self.modal.clone() {
            UiModal::AddChats => {
                self.draw_add_chats(ui);
            },
            UiModal::SearchConfirmation(chat) => {
                self.draw_search_modal(ui, &chat);
            }
            UiModal::None => {}
        }
        
        
        self.draw_search_results(ui);
        
        self.draw_chats_panel(ui);
        self.draw_logger(ui);
        self.draw_uploader(ui);
       
    }
    pub fn log(&mut self, log: Log) {
        self.logger.log(log);
    }
}