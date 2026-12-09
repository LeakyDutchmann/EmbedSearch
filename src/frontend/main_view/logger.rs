use super::MainScreen;


pub struct Logger {
    history: Vec<String>,
    receiver: tokio::sync::mpsc::Receiver<String>,
}

impl Logger {
    pub fn new(receiver: tokio::sync::mpsc::Receiver<String>) -> Self {
        Logger {
            history: Vec::new(),
            receiver,
        }
    }
    pub fn log(&mut self, line: &str) {
        self.history.push(line.to_string())
    }
    pub fn pump_events(&mut self) {
        while let Ok(event) = self.receiver.try_recv() {
            self.log(&event);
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
                ui.label("Logs");
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                let total_rows = logger.history.len();
                egui::ScrollArea::vertical()
                    .show_rows(ui, 20.0, total_rows, |ui, row_range| {
                        ui.take_available_width();
                        for row in row_range {
                            let line = &logger.history[row];
                            ui.label(line);
                        }
                    });
            });
    } 
}