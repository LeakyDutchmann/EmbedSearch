pub mod handlers;
pub mod requests;
pub mod types;

use crate::backend;
use backend::reporter::BackendEvent;
use backend::search::SearchEngine;

use types::InitializeResponse;
use requests::Request;

pub struct BackEnd {
    sender: tokio::sync::mpsc::Sender<Request>,
}

impl BackEnd {
    pub fn initialize(logger_tx: tokio::sync::mpsc::Sender<BackendEvent>) -> Self {
        
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Request>(4096);

        let _ = tokio::spawn(async move {
            let mut engine = SearchEngine::initialize(logger_tx).await.unwrap();
            
            while let Some(req) = rx.recv().await {
                match req {
                    Request::ReqLoginCode { phone, feedback} => {
                        let res = engine.request_login_code(phone).await;
                        let _ = feedback.send(res);
                    },
                    Request::SignIn { code , feedback} => {
                        let res = engine.sign_in(&code).await;
                        let _ = feedback.send(res);
                    },
                    Request::SignIn2FA { password, feedback } => {
                        let res = engine.sign_in_2fa(&password).await;
                        let _ = feedback.send(res);
                    }   
                    Request::IsAuthorized{feedback} => {
                        let res = engine.is_authorized().await;
                        let _ = feedback.send(res);
                    },
                    Request::RefreshAppData { feedback } => {
                        let result: anyhow::Result<InitializeResponse> = handlers::refresh_app_data(&mut engine).await;
                        let _ = feedback.send(result);
                        
                    },
                    Request::SetWorkingChats { chats, feedback } => {
                        let result: anyhow::Result<()> = handlers::set_working_chats(&mut engine, chats).await;
                        let _ = feedback.send(result);
                    }, 
                    Request::IndexChats { feedback, ids} => {
                        let result = engine.index_chats(ids).await;
                        let _ = feedback.send(result);
                    },
                    Request::UpdateChats{ feedback} => {
                        let result = engine.update_chats().await;
                        let _ = feedback.send(result);
                    }
                    Request::InitializeAppData { feedback } => {
                        let result: anyhow::Result<InitializeResponse> = handlers::initialize_app_data(&mut engine).await;
                        let _ = feedback.send(result);
                    }
                    Request::UploadImage { feedback } => {
                        let result = engine.upload_image().await;
                        let _ = feedback.send(result);
                    },
                    Request::SearchImage { feedback, source, img } => {
                        let result = handlers::search_image(&mut engine, source, img).await;
                        let _ = feedback.send(result);
                    },
                    Request::GetImages { feedback, images} => {
                        println!("received get_images request");
                        let result = handlers::get_images(&mut engine, images).await;
                        println!("Sent get_images result");
                        let _ = feedback.send(result);
                    },
                    Request::FetchCounters { feedback, source } => {
                        let result = handlers::fetch_counters(&mut engine, source).await;
                        let _ = feedback.send(result);
                        
                    },
                    Request::CopyOutgoingImage { feedback, source } => {
                        let result = handlers::copy_outgoing_image(source).await;
                        let _ = feedback.send(result);
                    }
                    _ => {
                        
                    }
                }
            }
        });

        BackEnd {sender: tx,}
    }
}