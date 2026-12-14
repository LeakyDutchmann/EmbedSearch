use crate::{backend::reporter::BackendEvent, frontend::main_view::enums::BackGroundTask};
use egui::Color32;
use super::MainScreen;


pub const BLUE: Color32   = Color32::from_rgb(40, 150, 255);
pub const YELLOW: Color32 = Color32::from_rgb(210, 153, 34);
pub const RED: Color32    = Color32::from_rgb(248, 81, 73);


pub enum Log {
    Error{err: String, new: bool},
    Log{log: String, new: bool},
}


pub struct Logger {
    history: Vec<Log>,
    progress: Option<f32>,
    progress_message: Option<String>,
    receiver: tokio::sync::mpsc::Receiver<BackendEvent>,
}

impl Logger {
    pub fn new(receiver: tokio::sync::mpsc::Receiver<BackendEvent>) -> Self {
        Logger {
            history: Vec::new(),
            progress: None,
            progress_message: None,
            receiver,
        }
    }
    pub fn update_progression(&mut self, progress: f32, message: String) {
        self.progress = Some(progress);
        self.progress_message = Some(message);
    }
    pub fn start(&mut self) {
        self.progress = Some(0.0);
    }
    pub fn finish(&mut self) {
        self.progress = None;
        self.progress_message = None;
    }
    pub fn log(&mut self, log: Log) {
        self.history.push(log)
    }
    pub fn pump_events(&mut self) {
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                BackendEvent::Error(e) => {
                     self.log(Log::Error{err: e, new: true});
                },
                BackendEvent::Log(l) => {
                    self.log(Log::Log{log: l, new: true});
                },
                BackendEvent::Progress{progress, message} => {
                    self.progress = Some(progress);
                    self.progress_message = Some(message);
                },
                BackendEvent::Finished => {
                    self.progress = None;
                    self.progress_message = None;
                },
                BackendEvent::Started => {
                    self.progress = Some(0.0);
                }
            }
        }
    }
}


impl MainScreen {
    pub fn draw_logger(&mut self, ui: &mut egui::Ui) {
        let logger = &mut self.logger;
        let min_size = ui.available_height() / 3.0;
        let max_size = ui.available_height() / 1.5;
        egui::Panel::bottom(egui::Id::unique("LoggerPanel"))
            .min_size(min_size)
            .max_size(max_size)
            .resizable(true)
            .drag_to_open(true)
            .show(ui, |ui| {
                ui.take_available_space();
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label("Logs");

                    if let Some(progress) = logger.progress {
                        let mut pbar = egui::ProgressBar::new(progress)
                        .desired_width(ui.available_width())
                        .fill(BLUE);
                        
                        if let Some(msg) = &logger.progress_message {
                            pbar = pbar.text(egui::RichText::new(msg));
                        }
                        ui.add(
                            pbar
                        );
                    }
                    
                });
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                let total_rows = logger.history.len();
                egui::ScrollArea::vertical()
                    .show_rows(ui, 20.0, total_rows, |ui, row_range| {
                        ui.take_available_width();
                        for row in row_range {
                            let line = &mut logger.history[row];
                            let mut newly_added = false;
                            let response = match line {
                                Log::Error{err, new} => {
                                    if *new {
                                        newly_added = true;
                                        *new = false;
                                    }
                                    ui.label(
                                        egui::RichText::new(err.clone())
                                        .color(YELLOW)
                                    )
                                    
                                },
                                Log::Log{log, new} => {
                                    if *new {
                                        newly_added = true;
                                        *new = false;
                                    }
                                    ui.label(
                                        egui::RichText::new(log.clone())
                                            .color(BLUE)
                                    )
                                }
                            };
                            if newly_added {
                                response.scroll_to_me(Some(egui::Align::TOP));
                            }
                            
                        }
                    });
            });
    } 
}