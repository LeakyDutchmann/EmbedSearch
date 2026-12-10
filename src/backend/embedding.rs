use image::{DynamicImage, GenericImageView};
use ndarray::{Array4, Array2};
use ort::value::Tensor;
use std::path::Path;

use crate::backend::types::{ChatId, MessageId, PendingImage, TopicId};
use crate::backend::reporter::{Reporter, BackendEvent, fraction};

pub struct IndexedImage {
    pub embedding: Box<[f32]>,
}

pub struct DbIndexedImage {
    pub chat_id: ChatId,
    pub msg_id: MessageId,
    pub topic_id: Option<TopicId>,
    pub embedding: Box<[f32]>,
}

pub struct RawIndexedImage {
    pub msg_id: MessageId,
    pub embedding: Box<[f32]>,
    pub topic_id: Option<TopicId>,
}

pub struct Embedder {
    pub session: ort::session::Session, 
    pub reporter: Reporter,
}           

impl Embedder {
    pub fn initialize(model_path: impl AsRef<Path>, logger_tx: tokio::sync::mpsc::Sender<BackendEvent>) -> anyhow::Result<Self> {
        let env = ort::init()
            .with_name("EmbedSearch")
            .build()?;
        let session = ort::session::Session::builder(&env)?.commit_from_file(model_path)?;
    
        Ok(Embedder {
            session,
            reporter: Reporter {
                tx: logger_tx
            }
        })
    }
    pub async fn index_images(&mut self, pending: Vec<PendingImage>) -> anyhow::Result<Vec<RawIndexedImage>> {
        let mut embeds: Vec<RawIndexedImage> = Vec::new();
        
        let total = pending.len();
        let mut done = 0;
        let mut last = tokio::time::Instant::now();
        
        for image in pending {
            
            done += 1;
            if done == total || last.elapsed() >= tokio::time::Duration::from_millis(100) {
                let progress = fraction(done, total);
                self.reporter.log(BackendEvent::Progress {
                    progress,
                    message: format!("Indexing images: {}/{}", done, total) 
                }).await;
                last = tokio::time::Instant::now();
            }
                  
            let Ok(embedding) = self.create_embedding(image.img) else {
                self.reporter.log(BackendEvent::Error(format!("Failed to create embedding"))).await;
                continue
            };
            embeds.push(RawIndexedImage {
                embedding,
                msg_id: image.msg_id,
                topic_id: image.topic_id,
            });
        }

        Ok(embeds)
    }
    pub fn create_embedding(&mut self, img: DynamicImage) -> anyhow::Result<Box<[f32]>> {
        let preprocessed = preprocess_img(img);
        let input_ids = Array2::<i64>::zeros((1, 1));
        let attention_mask = Array2::<i64>::ones((1, 1));

        let input_ids = Tensor::from_array(input_ids)?;
        let attention_mask = Tensor::from_array(attention_mask)?;
        let pixel_values = Tensor::from_array(preprocessed)?;
        
        let outputs = self.session.run(ort::inputs![
            "input_ids" => input_ids.clone(),
            "pixel_values" => pixel_values,
            "attention_mask" => attention_mask.clone()
        ])?;

        let val = &outputs["image_embeds"];
        let tensor = val.try_extract_tensor::<f32>()?;
        Ok(tensor.1.to_vec().into_boxed_slice())
    }
}

fn preprocess_img(img: DynamicImage) -> Array4<f32>{

    let (w, h) = img.dimensions();

    let scale_factor = 224.0 / w.min(h) as f32;

    let new_w = (w as f32 * scale_factor).round() as u32;
    let new_h = (h as f32 * scale_factor).round() as u32;
    
    let img = img.resize_exact(
        new_w,
        new_h,
        image::imageops::FilterType::Lanczos3
    );
    let crop_x = (img.width() - 224) / 2;
    let crop_y = (img.height() - 224) /2;

    let img = img.crop_imm(crop_x, crop_y, 224, 224);
    let rgb = img.to_rgb8();


    let mut tensor = Array4::zeros((1, 3, 224, 224));

    for y in 0..224 {
        for x in 0..224 {
            let pixel = rgb.get_pixel(x, y);
            let r = pixel[0] as f32 /255.0;
            let g = pixel[1] as f32 / 255.0;
            let b = pixel[2] as f32 / 255.0;
            
            tensor[[0, 0, y as usize, x as usize]] = (r - 0.48145466) / 0.26862954;

            tensor[[0, 1, y as usize, x as usize]] = (g - 0.4578275) / 0.26130258;

            tensor[[0, 2, y as usize, x as usize]] = (b - 0.40821073) / 0.27577711;

        }
    }
    tensor 
}