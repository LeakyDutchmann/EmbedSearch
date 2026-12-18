use super::BackEnd;
use super::types::{InitializeResponse, Pending, Counter};

use crate::backend;
use crate::frontend;

use backend::types::{AppSideAuthError, DecodedImage, ChatId, TopicId};
use backend::search::SearchResult;
use frontend::main_view::{
    types::LoadedImage,
    selection::SearchSource,
    upload::UploadedImage,
};

use std::collections::{HashMap, HashSet};
use tokio::sync::oneshot;


pub enum Request {
    ReqLoginCode{
        phone: String,
        feedback: oneshot::Sender::<anyhow::Result<()>>,
    },
    SignIn{
        code: String,
        feedback: oneshot::Sender::<anyhow::Result<(), AppSideAuthError>>,
    },
    SignIn2FA {
        password: String,
        feedback: oneshot::Sender::<anyhow::Result<()>>,
    },
    IsAuthorized {
        feedback: oneshot::Sender<anyhow::Result<bool>>,
    },
    InitializeAppData {
        feedback: oneshot::Sender<anyhow::Result<InitializeResponse>>
    },
    RefreshAppData {
        feedback: oneshot::Sender<anyhow::Result<InitializeResponse>>
    },
    UploadImage {
        feedback: oneshot::Sender<anyhow::Result<DecodedImage>>
    },
    GetChats,
    SetWorkingChats{
        chats: HashMap<ChatId, Option<HashSet<TopicId>>>,
        feedback: oneshot::Sender<anyhow::Result<()>>
    },
    LoadIndexed,
    IndexChats{
        feedback: oneshot::Sender<anyhow::Result<()>>,
        ids: Vec<ChatId>
    },
    UpdateChats{
        feedback: oneshot::Sender<anyhow::Result<()>>
    },
    SearchImage{
        feedback: oneshot::Sender<anyhow::Result<Vec<SearchResult>>>, 
        source: SearchSource,
        img: UploadedImage
    },
    GetImages{
        feedback: oneshot::Sender<anyhow::Result<Vec<LoadedImage>>>,
        images: Vec<SearchResult>
    },
    FetchCounters{
        feedback: oneshot::Sender<anyhow::Result<Vec<Counter>>>, 
        source: Vec<ChatId> 
    },
    CopyOutgoingImage{
        feedback: oneshot::Sender<anyhow::Result<()>>,
        source: egui::ColorImage
    },
}


impl BackEnd {
    pub fn is_authorized(&mut self) -> anyhow::Result<Pending<bool>>{
        let (rp_tx, rx) = tokio::sync::oneshot::channel();

        self.sender
            .try_send(Request::IsAuthorized { feedback: rp_tx })?;
        
        Ok(Pending { receiver: rx })
    }
    pub fn request_login_code(&self, phone: String) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::ReqLoginCode { phone, feedback: rp_tx})?;
        Ok(Pending{receiver: rx})
    }
    pub fn sign_in(&self, code: String) -> anyhow::Result<Pending<(), AppSideAuthError>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SignIn { code, feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn sign_in_2fa(&self, password: String) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SignIn2FA { password, feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn get_app_data(&self) -> anyhow::Result<Pending<InitializeResponse>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::RefreshAppData { feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn restore_environment(&self) -> anyhow::Result<Pending<InitializeResponse>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::InitializeAppData { feedback: rp_tx })?;
        Ok(Pending{receiver: rx})
    }
    pub fn set_working_chats(&self, chats: HashMap<ChatId, Option<HashSet<TopicId>>>) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SetWorkingChats {feedback: rp_tx, chats: chats})?;
        Ok(Pending { receiver: rx })
    }
    pub fn index_chats(&self, ids: Vec<ChatId>) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::IndexChats{feedback: rp_tx, ids})?;
        Ok(Pending {receiver: rx })
    }
    pub fn update_chats(&self) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::UpdateChats { feedback: rp_tx })?;
        Ok(Pending {receiver: rx })
    }
    pub fn upload_image(&self) -> anyhow::Result<Pending<DecodedImage>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::UploadImage{feedback: rp_tx})?;
        Ok(Pending {receiver: rx })
    }
    pub fn search_image(&self, source: SearchSource, uploaded: UploadedImage) -> anyhow::Result<Pending<Vec<SearchResult>>>{
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::SearchImage{feedback: rp_tx, source, img: uploaded})?;
        Ok(Pending {receiver: rx })
    }
    pub fn get_images(&self, images: Vec<SearchResult>) -> anyhow::Result<Pending<Vec<LoadedImage>>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::GetImages{feedback: rp_tx, images})?;
        println!("Sent get_images request");
        Ok(Pending {receiver: rx })
    }
    pub fn fetch_counters(&self, source: Vec<ChatId>) -> anyhow::Result<Pending<Vec<Counter>>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::FetchCounters { feedback: rp_tx, source })?;
        Ok(Pending {receiver: rx })
    }
    pub fn copy_outgoing(&self, img: egui::ColorImage) -> anyhow::Result<Pending<()>> {
        let (rp_tx, rx) = oneshot::channel();
        self.sender.try_send(Request::CopyOutgoingImage { feedback: rp_tx, source: img})?;
        Ok(Pending {receiver: rx })
    }
}