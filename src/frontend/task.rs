use crate::backend::protocol::types::Pending;

pub fn drive<T, E: std::fmt::Display>(slot: &mut Option<Pending<T, E>>, action: impl FnOnce() -> anyhow::Result<Pending<T, E>> ) -> Option<anyhow::Result<T, E>> {
    match slot {
        None => {
            if let Ok(p) = action() {
                *slot = Some(p); None
            } else {
                None
            }          
        },
        Some(p) => {
            p.try_take()
        }
    }
}