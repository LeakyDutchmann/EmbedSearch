pub mod chats_panel;
pub mod add_chats;
pub mod data;
pub mod selection;
pub mod types;
pub mod enums;
pub mod upload;

use crate::backend::types::{ChatId, TopicId};
use crate::backend::protocol::{Pending, InitializeResponse, BackEnd};
use super::task::drive;
use super::widgets::draw_avatar_placeholder;


use selection::Selection;
use data::AppData;
use enums::{UiModal, BackGroundTask};
use upload::UploadedImage;


pub struct MainScreen {
    app_data: AppData,
    selection: Selection,
    modal: UiModal,
    error: Option<String>,
    task: BackGroundTask,
    input: String,
    uploaded_image: Option<UploadedImage>,
}

impl MainScreen {
    pub fn from_init_resp(resp: InitializeResponse) -> Self {
        let app_data = AppData::from_init(resp);
        MainScreen {
            app_data,
            selection: Selection::init(),
            modal: UiModal::None,
            error: None,
            task: BackGroundTask::None,
            input: String::new(),
            uploaded_image: None,
        }
    }
    fn step(&mut self, backend: &BackEnd, ctx: &egui::Context) -> anyhow::Result<()> {
        match &mut self.task {
            BackGroundTask::AddingChats(p) => {
                if let Some(res) = drive(p, || backend.set_working_chats(self.selection.get_selected_chats())) {
                    res?;
                    self.selection.clear();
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
                if let Some(res) = drive(p, || backend.index_chats()) {
                    res?;
                    self.task = BackGroundTask::None;
                }
            },
            BackGroundTask::UploadingImage(p) => {
                if let Some(res) = drive(p, || backend.upload_image()) {
                    let img = res?;
                    let gui_image = egui::ColorImage::from_rgba_unmultiplied(
                        [img.width, img.height],
                        &img.rgba
                    );
                    let texture = ctx.load_texture(
                        "UploadedImg",
                        gui_image,
                        egui::TextureOptions::default()
                    );
                    let uploaded = UploadedImage {
                        handle: texture,
                        raw: img.rgba
                    };
                    self.uploaded_image = Some(uploaded);
                    self.task = BackGroundTask::None;
                }
            }
            BackGroundTask::None => {
                
            }
        }
        Ok(())
    }
    pub fn update(&mut self, backend: &BackEnd, ctx: &egui::Context) {
        match self.step(backend, ctx) {
            Ok(_) => {
                
            },
            Err(e) => {
                println!("Error ocured: {}", e);
                self.task = BackGroundTask::None;
            }
        }
    }
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        if self.modal == UiModal::AddChats {
            self.draw_add_chats(ui);
        }
        
        self.draw_chats_panel(ui);
        self.draw_uploader(ui);
    }
}