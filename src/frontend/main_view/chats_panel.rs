use crate::frontend::widgets::draw_avatar_placeholder;

use super::MainScreen;
use super::{UiModal, BackGroundTask, AppData, Selection};
use super::types::{RowData, CHAT_ROW_HEIGHT, UiChat};

impl MainScreen {
    pub fn draw_chats_panel(&mut self, ui: &mut egui::Ui) {
        let max_size = ui.available_width() / 2.0;
        egui::Panel::left(egui::Id::unique("LeftP"))
            .min_size(200.0)
            .max_size(max_size)
            .resizable(true)
            .show(ui, |ui| {
                egui::Frame::new()
                    .corner_radius(10.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {     
                        draw_header(ui, &mut self.modal, &mut self.task);
                        ui.add_space(10.0);
                        draw_chats_list(ui, &mut self.task, &self.app_data, &mut self.selection, &mut self.modal);
                    });
        });
    }
}

fn draw_chats_list(ui: &mut egui::Ui, task: &mut BackGroundTask, app_data: &AppData, selection: &mut Selection, modal: &mut UiModal) {
    egui::ScrollArea::vertical()
        .show(ui, |ui| {
            match task {
                BackGroundTask::AddingChats(_) => {
                    egui::Frame::new()
                        .show(ui, |ui| {
                            ui.label("Setting working chats...");
                            ui.add_space(10.0);
                            ui.spinner();
                        });
                }
                BackGroundTask::Refreshing(_) => {
                    egui::Frame::new()
                        .show(ui, |ui| {
                            ui.label("Refreshing data...");
                            ui.add_space(10.0);
                            ui.spinner();
                        });
                },
                BackGroundTask::Indexing(_) => {
                    egui::Frame::new()
                        .show(ui, |ui| {
                            ui.label("Indexing images...");
                            ui.add_space(10.0);
                            ui.spinner();
                        });
                },
                BackGroundTask::UpdatingChats(_) => {
                    egui::Frame::new()
                        .show(ui, |ui| {
                            ui.label("Updating chats...");
                            ui.add_space(10.0);
                            ui.spinner();
                        });
                }
                _ => {
                    let rows = app_data.indexed_chats.len();
                    let row_height = CHAT_ROW_HEIGHT;
                    
                    let row = RowData {
                        height: row_height,
                        count: rows,
                    };
                    let chats = &app_data.indexed_chats.iter().map(|c| c.1.clone()).collect::<Vec<UiChat>>();
                    
                    egui::ScrollArea::vertical()
                        .show_rows(ui, row.height, row.count, |ui, row_range| {
                            for row in row_range {
                                let chat = &chats[row];
                                let mut f = egui::Frame::new();

                                let inner = f.show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            draw_avatar_placeholder(ui);
                                            ui.label(&chat.name);
                                            ui.add_space(ui.available_width());
                                        });
                                });
                                
                                let response = ui.interact(
                                    inner.response.rect,
                                    ui.id().with(&chat.id),
                                    egui::Sense::click(),
                                );
                                
                                if response.hovered() {
                                    ui.painter().rect_stroke(
                                            inner.response.rect,
                                            10.0,
                                            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(70, 70, 70, 255)),
                                            egui::StrokeKind::Outside,
                                        );
                                }
                                if response.clicked() {
                                    println!("Opening modal");
                                    *modal = UiModal::SearchConfirmation(chat.clone());
                                }
                            }
                        });
                }
            }
        });
}

fn draw_header(ui: &mut egui::Ui, modal: &mut UiModal, task: &mut BackGroundTask) {
    ui.heading("Chats");
    ui.horizontal(|ui| {
        if ui.button("Add chats").clicked() {
            *modal = UiModal::AddChats;
        }
        if ui.button("update").clicked() {
            *task = BackGroundTask::UpdatingChats(None);
        }
    });
    ui.separator();
}