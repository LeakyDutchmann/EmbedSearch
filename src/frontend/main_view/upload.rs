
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
        let max_width = ui.available_width();
        let max_height = ui.available_height();
        egui::CentralPanel::default()
            .show(ui, |ui| {
                egui::Resize::default()
                    .min_height(300.0)
                    .min_width(300.0)
                    .max_height(max_height)
                    .max_width(max_width)
                    .show(ui, |ui| {
                        let h = ui.available_height();
                        let w = ui.available_width();
                        match self.task {
                            BackGroundTask::None => {
                                let upload = match &self.uploaded_image {
                                    Some(uploaded) => {
                                        ui.add_sized([w, h], egui::Image::new(&uploaded.handle)
                                            .fit_to_exact_size(egui::vec2(w, h))
                                            .sense(egui::Sense::click())
                                        )
                                    },
                                    None => {
                                        ui.add_sized([w, h], egui::Button::new(
                                            egui::RichText::new("Upload").size(24.0)
                                        ))
                                    }
                                };
                                
                                if upload.clicked() {
                                    self.task = BackGroundTask::UploadingImage(None)        
                                }
                                if upload.hovered() {
                                    let painter = ui.painter();
                                
                                    // Dark transparent overlay
                                    painter.rect_filled(
                                        upload.rect,
                                        0.0,
                                        egui::Color32::from_black_alpha(180),
                                    );
                                
                                    painter.text(
                                        upload.rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "Upload",
                                        egui::FontId::proportional(24.0),
                                        egui::Color32::WHITE,
                                    );
                                }
                            },
                            _ => {
                                
                                let unavailable = match &self.uploaded_image {
                                    Some(uploaded) => {
                                        ui.add_sized([w, h], egui::Image::new(&uploaded.handle)
                                            .fit_to_exact_size(egui::vec2(w, h))
                                            .sense(egui::Sense::click())
                                        )
                                    },
                                    None => {
                                        ui.add_sized([w, h], egui::Button::new(
                                            egui::RichText::new("Unavailable")
                                                .color(egui::Color32::RED)
                                                .size(24.0)
                                            
                                        ))
                                    }
                                };
                                
                                
                                if unavailable.clicked() {
                                    let painter = ui.painter();
                                
                                    // Dark transparent overlay
                                    painter.rect_filled(
                                        unavailable.rect,
                                        0.0,
                                        egui::Color32::from_rgba_unmultiplied(255, 0, 0, 180),
                                    );
                                
                                    // painter.text(
                                    //     unavailable.rect.center(),
                                    //     egui::Align2::CENTER_CENTER,
                                    //     "No!",
                                    //     egui::FontId::proportional(24.0),
                                    //     egui::Color32::WHITE,
                                    // );
                                }

                                if unavailable.hovered() {
                                    let painter = ui.painter();
                                
                                    // Dark transparent overlay
                                    painter.rect_filled(
                                        unavailable.rect,
                                        0.0,
                                        egui::Color32::from_rgba_unmultiplied(160, 0, 0, 180),
                                    );
                                
                                    painter.text(
                                        unavailable.rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "Unavailable",
                                        egui::FontId::proportional(24.0),
                                        egui::Color32::WHITE,
                                    );
                                }
                            }
                        }
                    });
            });
       
        
        
    }
}