//! CPU-only port of lane1_detection_fixed.py. No GodwinMix writes.
use image::RgbImage;
use ort::{session::Session, value::Tensor};
use sha2::{Digest, Sha256};
use std::{path::Path, time::Instant};
use crate::geometry::{iou, Detection, Rect};

pub const SIZE: usize = 416;
const ROWS: usize = 3549;
const COLS: usize = 85;
const MODEL_HASH: &str = "c789161ed43c8269fcd4e67c67eeeb4e80c622da2eb296a20bc6007bd18a0b7d";

type Result<T> = std::result::Result<T, String>;

pub struct Detector { session: Session, confidence: f32 }

impl Detector {
    pub fn new(model: &Path, dll: &Path, confidence: f32) -> Result<Self> {
        if !(0.0..=1.0).contains(&confidence) { return Err("invalid confidence".into()); }
        let bytes = std::fs::read(model).map_err(|e| e.to_string())?;
        let hash = format!("{:x}", Sha256::digest(&bytes));
        if hash != MODEL_HASH { return Err("Model SHA-256 does not match the verified export".into()); }
        // With load-dynamic no ORT binary is downloaded or linked at build time.
        // The operator supplies the installed ONNX Runtime DLL's absolute path.
        let _ = ort::init_from(dll).map_err(|e| e.to_string())?.commit();
        let mut builder = Session::builder().map_err(|e| e.to_string())?
            .with_intra_threads(2).map_err(|e| e.to_string())?
            .with_inter_threads(1).map_err(|e| e.to_string())?;
        let session = builder.commit_from_file(model).map_err(|e| e.to_string())?;
        Ok(Self { session, confidence })
    }

    pub fn detect(&mut self, image: &RgbImage) -> Result<(Vec<Detection>, f64)> {
        let (w,h) = image.dimensions();
        let (input, scale) = preprocess(image)?;
        let tensor = Tensor::from_array(([1usize,3,SIZE,SIZE], input.into_boxed_slice()))
            .map_err(|e| e.to_string())?;
        let start = Instant::now();
        let outputs = self.session.run(ort::inputs![tensor]).map_err(|e| e.to_string())?;
        let ms = start.elapsed().as_secs_f64()*1000.0;
        let (shape, data) = outputs[0].try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
        if &shape[..] != &[1, ROWS as i64, COLS as i64] || data.len() != ROWS*COLS {
            return Err(format!("Unexpected model output shape: {:?}", shape));
        }
        let detections = decode(data, scale, w, h, self.confidence);
        Ok((detections, ms))
    }
}

/// Raw BGR 0..255 float32 NCHW; top-left letterbox with constant padding 114.
/// Half-pixel bilinear resize follows OpenCV INTER_LINEAR's pixel mapping.
/// The exact fixed-point rounding may differ by one intensity level.
fn preprocess(image:&RgbImage)->Result<(Vec<f32>,f32)> {
    let (w,h)=image.dimensions();
    if w==0 || h==0 { return Err("Empty input image".into()); }
    let scale64=(SIZE as f64/h as f64).min(SIZE as f64/w as f64);
    let rw=((w as f64*scale64) as usize).max(1).min(SIZE);
    let rh=((h as f64*scale64) as usize).max(1).min(SIZE);
    let plane=SIZE*SIZE;
    let mut data=vec![114.0f32;3*plane];
    for y in 0..rh {
        let sy=((y as f64+0.5)*h as f64/rh as f64-0.5).clamp(0.0,h as f64-1.0);
        let y0=sy.floor() as u32; let y1=(y0+1).min(h-1); let dy=sy-y0 as f64;
        for x in 0..rw {
            let sx=((x as f64+0.5)*w as f64/rw as f64-0.5).clamp(0.0,w as f64-1.0);
            let x0=sx.floor() as u32; let x1=(x0+1).min(w-1); let dx=sx-x0 as f64;
            let p00=image.get_pixel(x0,y0); let p10=image.get_pixel(x1,y0);
            let p01=image.get_pixel(x0,y1); let p11=image.get_pixel(x1,y1);
            for c in 0..3 {
                let k=2-c; // RGB decoder -> BGR model input
                let a=p00[k] as f64*(1.0-dx)+p10[k] as f64*dx;
                let b=p01[k] as f64*(1.0-dx)+p11[k] as f64*dx;
                data[c*plane+y*SIZE+x]=(a*(1.0-dy)+b*dy).round().clamp(0.0,255.0) as f32;
            }
        }
    }
    Ok((data,scale64 as f32))
}

/// Model output object/class scores are already sigmoid activated.
fn decode(data:&[f32],scale:f32,w:u32,h:u32,confidence:f32)->Vec<Detection> {
    let mut candidates=Vec::new();
    let mut row=0;
    for stride in [8usize,16,32] {
        let cells=SIZE/stride;
        let s=stride as f32;
        for gy in 0..cells { for gx in 0..cells {
            let r=&data[row*COLS..(row+1)*COLS]; row+=1;
            let score=r[4]*r[5];
            if !score.is_finite() || score<confidence || !r[..4].iter().all(|v|v.is_finite()) { continue; }
            let cx=(r[0]+gx as f32)*s; let cy=(r[1]+gy as f32)*s;
            let width=r[2].clamp(-15.0,15.0).exp()*s;
            let height=r[3].clamp(-15.0,15.0).exp()*s;
            let rect=Rect {x1:((cx-width/2.0)/scale).clamp(0.0,w as f32-1.0),
                y1:((cy-height/2.0)/scale).clamp(0.0,h as f32-1.0),
                x2:((cx+width/2.0)/scale).clamp(0.0,w as f32-1.0),
                y2:((cy+height/2.0)/scale).clamp(0.0,h as f32-1.0)};
            if rect.width()>=4.0 && rect.height()>=8.0 { candidates.push(Detection{rect, confidence: score}); }
        }}
    }
    // Greedy per-class NMS on original floating-point boxes. Only person class.
    candidates.sort_by(|a,b| b.confidence.total_cmp(&a.confidence));
    let mut kept:Vec<Detection>=Vec::new();
    for candidate in candidates {
        if kept.iter().all(|k| iou(k.rect,candidate.rect)<=0.45) { kept.push(candidate); }
    }
    for detection in &mut kept { detection.rect=detection.rect.rounded(); }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preprocess_bgr_padding() {
        let image=RgbImage::from_pixel(4,2,image::Rgb([1,2,3]));
        let (d,s)=preprocess(&image).unwrap(); let p=SIZE*SIZE;
        assert_eq!(s,104.0); assert_eq!([d[0],d[p],d[2*p]],[3.0,2.0,1.0]);
        assert_eq!(d[208*SIZE],114.0);
    }
    #[test]
    fn grid_decode_and_person_score() {
        let mut raw=vec![0.0;ROWS*COLS];
        let i=(15*52+10)*COLS;
        raw[i]=0.5; raw[i+1]=0.5; raw[i+2]=2.0; raw[i+3]=3.0;
        raw[i+4]=0.9; raw[i+5]=0.8;
        let d=decode(&raw,1.0,416,416,0.25);
        assert_eq!(d.len(),1); assert!((d[0].confidence-0.72).abs()<0.001);
        assert!((d[0].rect.center().0-84.0).abs()<1.0);
    }
}
