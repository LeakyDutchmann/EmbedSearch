
use super::MainScreen;
use super::BackGroundTask;

impl MainScreen {
    pub fn draw_uploader(&mut self, ui: &mut egui::Ui) {
        match self.task {
            BackGroundTask::None => {
                let upload = match &self.uploaded_image {
                    Some(texture) => {
                        ui.add_sized([400.0, 400.0], egui::Button::image(
                            egui::Image::new(texture).fit_to_exact_size(egui::vec2(350.0, 350.0))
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
                    Some(texture) => {
                        ui.add_sized([400.0, 400.0], egui::Button::new(
                            egui::Image::new(texture).fit_to_exact_size(egui::vec2(350.0, 350.0))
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