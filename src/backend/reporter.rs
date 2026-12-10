

pub enum BackendEvent {
    Log(String),
    Progress{progress: f32, message: String},
    Error(String),
    Finished,
    Started,
}


pub struct Reporter {
    pub tx: tokio::sync::mpsc::Sender<BackendEvent>,
}

impl Reporter {
    pub async fn log(&mut self, event: BackendEvent) {
        let _ = self.tx.send(event).await;
    }
}


pub fn fraction(done: usize, total: usize) -> f32 {
    if total == 0 { 1.0 } else { (done as f32 / total as f32).min(1.0) }
}