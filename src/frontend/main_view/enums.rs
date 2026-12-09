use super::{Pending, InitializeResponse, types::{UiChat, LoadedImage}};

use crate::backend::{search::SearchResult, types::DecodedImage};
use crate::backend::protocol::{Counter};

pub enum BackGroundTask {
    AddingChats(Option<Pending<()>>),
    Refreshing(Option<Pending<InitializeResponse>>),
    Indexing(Option<Pending<()>>),
    UpdatingChats(Option<Pending<()>>),
    UploadingImage(Option<Pending<DecodedImage>>),
    SearchingImage(Option<Pending<Vec<SearchResult>>>),
    FetchingImages(Option<Pending<Vec<LoadedImage>>>),
    FetchingCounters(Option<Pending<Vec<Counter>>>),
    None,
}

#[derive(PartialEq, Clone)]
pub enum UiModal {
    AddChats,
    SearchConfirmation(UiChat),
    None,
}
