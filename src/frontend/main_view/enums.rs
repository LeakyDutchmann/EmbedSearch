use super::{Pending, InitializeResponse, types::{UiChat, LoadedImage}};

use crate::backend::{search::SearchResult, types::DecodedImage};
use crate::backend::protocol::types::Counter;

pub enum BackGroundTask {
    AddingChats(Option<Pending<()>>),
    Refreshing(Option<Pending<InitializeResponse>>),
    Indexing(Option<Pending<()>>),
    UpdatingChats(Option<Pending<()>>),
    UploadingImage(Option<Pending<DecodedImage>>),
    SearchingImage(Option<Pending<Vec<SearchResult>>>),
    FetchingImages(Option<Pending<Vec<LoadedImage>>>),
    FetchingCounters(Option<Pending<Vec<Counter>>>),
    CopyOutgoingImage(Option<Pending<()>>),
    None,
}

impl std::fmt::Debug for BackGroundTask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> Result<(), std::fmt::Error> {
        let line = match &self {
            BackGroundTask::AddingChats(_) => {
                "AddingChats"
            },
            BackGroundTask::FetchingCounters(_) => {
                "FetchingCounters"
            },
            BackGroundTask::FetchingImages(_) => {
                "Fetching images"
            },
            BackGroundTask::Indexing(_) => {
                "Indexing"
            },
            BackGroundTask::Refreshing(_) => {
                "Refreshing"
            },
            BackGroundTask::SearchingImage(_) => {
                "Searching"
            },
            BackGroundTask::UpdatingChats(_) => {
                "Updating"
            },
            BackGroundTask::UploadingImage(_) => {
                "Uploading"
            },
            BackGroundTask::CopyOutgoingImage(_) => {
                "Copying"
            }
            BackGroundTask::None => {
                "None"
            }
        };
        f.write_str(line)
    }
}

#[derive(PartialEq, Clone)]
pub enum UiModal {
    AddChats,
    SearchConfirmation(UiChat),
    None,
}
