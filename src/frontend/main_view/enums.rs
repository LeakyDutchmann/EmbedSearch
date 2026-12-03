use super::{Pending, InitializeResponse, types::{UiChat, LoadedImage}};

use crate::backend::{search::SearchResult, types::DecodedImage};


pub enum BackGroundTask {
    AddingChats(Option<Pending<()>>),
    Refreshing(Option<Pending<InitializeResponse>>),
    Indexing(Option<Pending<()>>),
    UploadingImage(Option<Pending<DecodedImage>>),
    SearchingImage(Option<Pending<Vec<SearchResult>>>),
    FetchingImages(Option<Pending<Vec<LoadedImage>>>),
    None,
}

#[derive(PartialEq, Clone)]
pub enum UiModal {
    AddChats,
    SearchConfirmation(UiChat),
    None,
}
