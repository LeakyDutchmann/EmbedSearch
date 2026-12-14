use super::MainScreen;

const TARGET_COL_WIDTH: f32 = 220.0;

impl MainScreen {
    ///BY DEFAULT I'M GONNA SHOW FIRST 50 RESULTS. LATER I'LL MAKE IT CHANGEABLE. 
    pub fn draw_search_results(&mut self, ui: &mut egui::Ui) {
        let max_size = ui.available_width() / 2.0;
        egui::Panel::right(egui::Id::unique("RightPanel"))
            .resizable(true)
            .max_size(max_size)
            .show(ui, |ui| {
                ui.take_available_space();
                egui::Frame::new()
                    .corner_radius(10.0)
                    .inner_margin(10.0)
                    .show(ui, |ui| {

                        let width = ui.available_width();
                        let cols = ((width / TARGET_COL_WIDTH).floor() as usize)
                            .max(1);
                        let col_width = width / cols as f32;

                        
                        ui.label("Results:");
                        if self.cache.images.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.horizontal_centered(|ui| {
                                    ui.label("No results found 8()")
                                });
                            });
                        }

                        let mut sorted: Vec<_> = self.cache.images.iter()
                            .map(|((c_id, id), (texture, similarity, _))| ((c_id.clone(), id.clone()), (texture.clone(), similarity.clone())))
                            .collect();
                        sorted.sort_by(|a, b| b.1.1.0.total_cmp(&a.1.1.0));
                        
                        egui::ScrollArea::vertical()
                            .show(ui, |ui| {
                                let mut heights = vec![0.0; cols];
                                ui.columns(cols, |columns| {
                                    for ((c_id, id), (texture, similarity)) in sorted {
                                        let shortest = {
                                            let mut h = f32::MAX;
                                            let mut i = 0;
                                            for (idx, height) in heights.iter().enumerate() {
                                                if *height < h {
                                                    h = *height;
                                                    i = idx;
                                                }
                                            }
                                            i
                                        };

                                        let [w, h] = texture.size();
                                        heights[shortest] += h as f32;

                                        let rendered_height =
                                            col_width * (h as f32) / (w as f32);
                                        
                                        let resp = columns[shortest].add(
                                            egui::Image::from_texture(&texture)
                                                .fit_to_exact_size(
                                                    egui::Vec2::new(col_width, rendered_height)
                                                ).sense(egui::Sense::click())
                                        );
                                        
                                        if resp.hovered() {
                                            if resp.secondary_clicked() {
                                                if let Some((_, _, img)) = self.cache.images.get(&(c_id, id)) {
                                                    self.outgoing_copy = Some(img.clone());
                                                }
                                            }
                                            
                                            let line = format!("Similarity: {:.2}%", similarity.0);
                                            
                                            let painter = columns[shortest].painter();

                                            painter.rect_filled(
                                                resp.rect,
                                                0.0,
                                                egui::Color32::from_black_alpha(180)
                                            );
                                            
                                            let center = resp.rect.center();
                                            
                                            painter.text(
                                                center,
                                                egui::Align2::CENTER_CENTER,
                                                &line,
                                                egui::FontId::proportional(24.0),
                                                egui::Color32::WHITE,
                                            );

                                            painter.text(
                                                center + egui::vec2(0.0, 30.0),
                                                egui::Align2::CENTER_BOTTOM,
                                                "Right click to copy into clipboard",
                                                egui::FontId::proportional(10.0),
                                                egui::Color32::WHITE,
                                            );
                                            
                                            
                                            
                                        }

                                        if resp.clicked() {
                                            
                                        }
                                    }
                                   

                                    
                                });
                                
                            });
                        
                    });
            });
    }
}
