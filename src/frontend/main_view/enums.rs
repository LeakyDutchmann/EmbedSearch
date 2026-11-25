use super::{Pending, InitializeResponse};

use crate::backend::types::DecodedImage;


pub enum BackGroundTask {
    AddingChats(Option<Pending<()>>),
    Refreshing(Option<Pending<InitializeResponse>>),
    Indexing(Option<Pending<()>>),
    UploadingImage(Option<Pending<DecodedImage>>),
    None,
}

#[derive(PartialEq)]
pub enum UiModal {
    AddChats,
    None,
}
