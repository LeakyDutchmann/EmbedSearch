use super::{Pending, InitializeResponse, types::UiChat};

use crate::backend::{search::SearchResult, types::DecodedImage};


pub enum BackGroundTask {
    AddingChats(Option<Pending<()>>),
    Refreshing(Option<Pending<InitializeResponse>>),
    Indexing(Option<Pending<()>>),
    UploadingImage(Option<Pending<DecodedImage>>),
    SearchingImage(Option<Pending<Vec<SearchResult>>>),
    None,
}

#[derive(PartialEq, Clone)]
pub enum UiModal {
    AddChats,
    SearchConfirmation(UiChat),
    None,
}
