mod detector;
mod geometry;
use detector::Detector;
use geometry::{select_stage,crop_for,Visible};
use std::{env,path::PathBuf,process::ExitCode};

fn main()->ExitCode{match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("ERROR: {e}");ExitCode::FAILURE}}}
fn run()->Result<(),String>{
    let mut args=env::args_os().skip(1);
    let mut model=None;let mut dll=None;let mut images=Vec::new();
    while let Some(key)=args.next(){match key.to_string_lossy().as_ref(){
        "--model"=>model=args.next().map(PathBuf::from),
        "--dll"=>dll=args.next().map(PathBuf::from),
        "--image"=>images.push(PathBuf::from(args.next().ok_or("missing image path")?)),
        "--help"=>{println!("lane1_rust_stage1 --model MODEL --dll DLL --image FRAME [--image FRAME ...]");return Ok(());},
        _=>return Err("Unknown argument. Run with --help".into()),
    }}
    let model=model.ok_or("--model is required")?;let dll=dll.ok_or("--dll is required")?;
    if images.is_empty(){return Err("Specify at least one --image".into());}
    let mut detector=Detector::new(&model,&dll,0.25)?;
    let mut results=Vec::new();
    for file in images{
        let image=image::open(&file).map_err(|e|format!("Image load failed: {e}"))?.to_rgb8();
        let (w,h)=image.dimensions();let (raw,ms)=detector.detect(&image)?;
        let stage=select_stage(&raw,w,h,None);
        // Static-image framing preview ONLY; this does not prove tracking.
        let visible:Vec<Visible>=stage.iter().enumerate().map(|(i,d)|Visible{id:i as u64+1,rect:d.rect,confidence:d.confidence}).collect();
        let (mode,crop)=crop_for(&visible,w,h);
        results.push(serde_json::json!({"image":file.file_name().unwrap_or_default().to_string_lossy(),"width":w,"height":h,"inference_ms":ms,"raw":raw,"stage":stage,"preview_mode":mode,"preview_crop":crop}));
    }
    println!("{}",serde_json::to_string(&results).map_err(|e|e.to_string())?);Ok(())
}
