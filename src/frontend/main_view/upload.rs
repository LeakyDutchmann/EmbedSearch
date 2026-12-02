
use egui::TextureHandle;

use super::MainScreen;
use super::BackGroundTask;


#[derive(Clone)]
pub struct UploadedImage {
    pub handle: TextureHandle,
    pub raw: Vec<u8>,
    pub height: u32,
    pub width: u32,
}

impl MainScreen {
    pub fn draw_uploader(&mut self, ui: &mut egui::Ui) {
        match self.task {
            BackGroundTask::None => {
                let upload = match &self.uploaded_image {
                    Some(uploaded) => {
                        ui.add_sized([400.0, 400.0], egui::Button::image(
                            egui::Image::new(&uploaded.handle).fit_to_exact_size(egui::vec2(350.0, 350.0))
                        ))
                    },
                    None => {
                        ui.add_sized([400.0, 400.0], egui::Button::new(
                            egui::RichText::new("Upload").size(20.0)
                        ))
                    }
                };
                
                if upload.clicked() {
                    self.task = BackGroundTask::UploadingImage(None)        
                }
            },
            _ => {
                
                let unavailable = match &self.uploaded_image {
                    Some(uploaded) => {
                        ui.add_sized([400.0, 400.0], egui::Button::new(
                            egui::Image::new(&uploaded.handle).fit_to_exact_size(egui::vec2(350.0, 350.0))
                        ))
                    },
                    None => {
                        ui.add_sized([400.0, 400.0], egui::Button::new(
                            egui::RichText::new("Unavailable during backend operation")
                                .color(egui::Color32::LIGHT_RED)
                                .size(20.0)
                        ))
                    }
                };
                
                if unavailable.clicked() {
                    
                }
            }
        }
    }
}