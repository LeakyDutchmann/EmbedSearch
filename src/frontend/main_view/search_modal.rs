use crate::frontend::main_view::selection::SearchSource;

use super::MainScreen;
use super::types::{UiChat, UiTopic};
use super::UiModal;
use super::BackGroundTask;

impl MainScreen {
    pub fn draw_search_modal(&mut self, ui: &mut egui::Ui, from: &UiChat) {
        egui::Modal::new(egui::Id::unique("SearchFrom"))
            .show(ui, |ui| {
                egui::Frame::new().inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let line = if from.topics.is_none() {
                                format!("Do you want to search images from {} ?", from.name)
                            } else {
                                format!("Select topic from {}, to search images", from.name)
                            };
                            ui.label(line);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Cancel").clicked() {
                                    self.modal = UiModal::None;
                                    self.selection.search_from = SearchSource::None;
                                }
                            })
                        });
                        ui.add_space(10.0);
                        
                        if let Some(topics) = &from.topics {   
                            ui.vertical_centered(|ui| {
                                for topic in topics.iter() {
                                    
                                    let selected = matches!(
                                        &self.selection.search_from,
                                        SearchSource::Topic(chat_id, topic_id)
                                            if chat_id == &from.id && topic_id == &topic.id 
                                    );
                                    
                                    let f = if selected {
                                        egui::Frame::new()
                                            .fill(egui::Color32::from_rgb(45, 50, 60))           
                                    } else {
                                        egui::Frame::new()
                                    }.inner_margin(10.0);

                                    let inner = f.show(ui, |ui| {
                                        ui.label(&topic.name);
                                    });
        
                                    let resp = ui.interact(
                                        inner.response.rect,
                                        ui.id().with(&topic.id),
                                        egui::Sense::CLICK,
                                    );
                                    
                                    if resp.hovered() {
                                        ui.painter().rect_stroke(
                                            resp.rect,
                                            10.0,
                                            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(70, 70, 70, 255)),
                                            egui::StrokeKind::Outside
                                        );
                                    }
        
                                    if resp.clicked() {
                                        if selected {
                                            self.selection.search_from = SearchSource::None;
                                        } else {
                                            self.selection.search_from = SearchSource::Topic(from.id.clone(), topic.id.clone())
                                        }
                                        
                                    }
                                    
                                }
                            });
                            if ui.button("Search").clicked() {
                                self.task = BackGroundTask::SearchingImage(None);
                                self.modal = UiModal::None;
                            }
                            
                        } else {
                            if ui.button("Search").clicked() {
                                self.selection.search_from = SearchSource::Chat(from.id.clone());
                                self.task = BackGroundTask::SearchingImage(None);
                                self.modal = UiModal::None;
                            }
                        }
                    });
                
            });
    }
}