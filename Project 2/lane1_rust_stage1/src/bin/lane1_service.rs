//! GodwinMix-hosted native Windows service. No admin-token fallback, no startup writes.
#[path="../detector.rs"] mod detector;
#[path="../geometry.rs"] mod geometry;
#[path="../service_control.rs"] mod control;
#[path="../service_live.rs"] mod live;
#[path="../service_engine.rs"] mod engine;
use godwinmix_sdk::prelude::*;
use serde_json::{json,Value};
use std::{path::{Path,PathBuf},sync::{Arc,Mutex,atomic::{AtomicBool,Ordering}},thread::{self,JoinHandle},process::ExitCode};
use geometry::Rect;
use control::Shared;

struct Options {enable:bool,source:String,seconds:u64,roi:Option<Rect>,fixed:bool,qa_disconnect:bool}
fn bad(message:impl Into<String>)->RpcError{RpcError::new(codes::INVALID_PARAMS,message.into())}
fn parse(v:Value)->Result<Options,RpcError>{
 let obj=v.as_object().ok_or_else(||bad("Expected an object with explicit enable true/false"))?;
 if obj.keys().any(|k|!matches!(k.as_str(),"enable"|"source"|"seconds"|"roi"|"fixed_roi"|"qa_disconnect")){return Err(bad("Unknown start argument"))}
 let enable=obj.get("enable").and_then(Value::as_bool).ok_or_else(||bad("Set enable explicitly to true or false"))?;
 let source=obj.get("source").and_then(Value::as_str).filter(|s|{
    !s.is_empty()&&s.len()<=128&&s.as_bytes()[0].is_ascii_alphanumeric()
    &&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'|b'.'))
 }).ok_or_else(||bad("Explicit GodwinMix source ID required (1..128 ASCII slug characters, no URL or path)"))?.to_owned();
 let seconds=match obj.get("seconds"){None=>180,Some(v)=>v.as_u64().ok_or_else(||bad("seconds must be an integer"))?};
 if !(30..=28800).contains(&seconds){return Err(bad("seconds must be 30 to 28800 (8 hours maximum)"))}
 let fixed=match obj.get("fixed_roi"){None=>false,Some(v)=>v.as_bool().ok_or_else(||bad("fixed_roi must be a boolean"))?};
 let roi=match obj.get("roi"){None=>None,Some(value)=>{
  let a=value.as_array().filter(|a|a.len()==4).ok_or_else(||bad("roi must be four normalized numbers"))?;
  let mut p=[0.0f32;4];for (i,v) in a.iter().enumerate(){p[i]=v.as_f64().filter(|x|x.is_finite()&&(0.0..=1.0).contains(x)).ok_or_else(||bad("ROI coordinates must be 0..1"))? as f32;}
  if p[0]>=p[2]||p[1]>=p[3]{return Err(bad("ROI corners must be ordered"))}
  Some(Rect{x1:p[0],y1:p[1],x2:p[2],y2:p[3]})}};
 if fixed&&roi.is_none(){return Err(bad("fixed_roi requires roi"))}
 let qa_disconnect=match obj.get("qa_disconnect"){None=>false,Some(v)=>v.as_bool().ok_or_else(||bad("qa_disconnect must be boolean"))?};
 if qa_disconnect&&!cfg!(feature="qa-recovery"){return Err(bad("QA fault injection disabled in this production build"))}
 if qa_disconnect&&(!enable||!(60..=300).contains(&seconds)){return Err(bad("QA disconnect requires enable=true and 60..300 seconds"))}
 Ok(Options{enable,source,seconds,roi,fixed,qa_disconnect})
}
fn result(value:Value)->ToolResult{ToolResult{content:json!([{"type":"text","text":value.to_string()}]),structured_content:Some(value),is_error:Some(false)}}
struct Worker {stop:Arc<AtomicBool>,join:JoinHandle<()>}
struct DirectorService {root:PathBuf,reporter:Option<Reporter>,shared:Shared,worker:Option<Worker>}
impl DirectorService {
 fn new(root:PathBuf)->Self{Self{root,reporter:None,shared:Arc::new(Mutex::new(json!({"state":"idle","automation":"READ ONLY","verified_takes":0,"verified_crops":0}))),worker:None}}
 fn status(&self)->Value{self.shared.lock().unwrap_or_else(|e|e.into_inner()).clone()}
 fn reap(&mut self){if self.worker.as_ref().is_some_and(|w|w.join.is_finished()){if let Some(w)=self.worker.take(){if w.join.join().is_err(){let mut v=self.shared.lock().unwrap_or_else(|e|e.into_inner());v["state"]=json!("error");v["automation"]=json!("READ ONLY");v["message"]=json!("Worker panicked");}}}}
 fn request_stop(&mut self){if let Some(w)=&self.worker{w.stop.store(true,Ordering::Release);let mut v=self.shared.lock().unwrap_or_else(|e|e.into_inner());if v["state"]=="running"||v["state"]=="starting"{v["state"]=json!("stopping");v["automation"]=json!("STOP REQUESTED");}}}
 fn start(&mut self,options:Options)->Result<ToolResult,RpcError>{
  let auth=PluginEnv::from_env();
  if !auth.started_by_core() || auth.token.trim().is_empty() {
      return Err(bad("Automation requires authenticated GodwinMix host credentials"));
  }
  control::Api::discover().map_err(bad)?;

  self.reap();if self.worker.is_some(){return Err(bad("A run is already active. Stop it and wait for idle or completed."))}
  let model=self.root.join("models").join("yolox_nano.onnx");let dll=self.root.join("runtime").join("onnxruntime.dll");
  if !model.is_file()||!dll.is_file(){return Err(bad("Installed model or ONNX Runtime DLL is missing; rebuild the bundle"))}
  let reporter=self.reporter.clone().ok_or_else(||bad("Core handshake has not completed"))?;
  let shared=self.shared.clone();let stop=Arc::new(AtomicBool::new(false));let cancel=stop.clone();
  *self.shared.lock().unwrap_or_else(|e|e.into_inner())=json!({"state":"starting","automation":"READ ONLY","operator_approved_writes":options.enable,"source":&options.source,"seconds":options.seconds,"verified_takes":0,"verified_crops":0});
  let join=thread::Builder::new().name("lane1-director".into()).spawn(move||{
    {let mut v=shared.lock().unwrap_or_else(|e|e.into_inner());v["state"]=json!("running");}
    let outcome=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||engine::run(model,dll,options.source,960,options.seconds as f64,options.roi,options.fixed,options.enable,options.qa_disconnect,cancel.clone(),shared.clone())));
    let error=match outcome{Ok(Ok(()))=>None,Ok(Err(e))=>Some(e),Err(_)=>Some("Native worker panicked".to_owned())};
    {let mut v=shared.lock().unwrap_or_else(|e|e.into_inner());v["automation"]=json!("READ ONLY");v["state"]=json!(if error.is_some(){"error"}else{"completed"});if let Some(e)=&error{v["message"]=json!(e);}}
    if let Some(e)=error{reporter.warn(format!("Lane 1 stopped: {e}"));reporter.set_health(Health::degraded("Lane 1 stopped; inspect status."));}else{reporter.info("Lane 1 worker stopped; no further automation writes.");reporter.set_health(Health::ok());}
  }).map_err(|_|RpcError::new(codes::INTERNAL_ERROR,"Unable to start worker"))?;
  self.worker=Some(Worker{stop,join});Ok(result(self.status()))
 }
}
impl Drop for DirectorService {fn drop(&mut self){self.request_stop();if let Some(w)=self.worker.take(){let _=w.join.join();}}}
impl Service for DirectorService {
 fn initialize(&mut self,ready:&Ready,reporter:Reporter)->Result<InitializeResult,RpcError>{
  if ready.api_level!=1||ready.version!="0.3.37"{return Err(bad("Only tested GodwinMix 0.3.37 API level 1 supported"))}
  self.reporter=Some(reporter.clone());reporter.info("Lane 1 native director loaded; idle, no automatic startup writes.");
  Ok(InitializeResult::default())
 }
 fn configure(&mut self,params:Value)->Result<Configure,RpcError>{if params.is_null()||params.as_object().is_some_and(|o|o.is_empty()){Ok(Configure::applied())}else{Err(bad("This Lane 1 service uses explicit start/stop tools, no persistent enable setting"))}}
 fn health(&mut self)->Health{self.reap();if self.status()["state"]=="error"{Health::degraded("Lane 1 run stopped; inspect status.")}else{Health::ok()}}
 fn tool_call(&mut self,name:&str,arguments:Value)->Result<ToolResult,RpcError>{
  let name=name.strip_prefix("lane1-director/").unwrap_or(name);
  match name{"start"=>self.start(parse(arguments)?),"status"=>{self.reap();Ok(result(self.status()))},"stop"=>{self.reap();self.request_stop();Ok(result(self.status()))},_=>Err(RpcError::new(codes::METHOD_NOT_FOUND,"Unknown Lane 1 tool"))}
 }
}
fn check_manifest(path:&Path)->Result<Manifest,String>{let manifest=Manifest::load(path).map_err(|e|e.to_string())?;let problems=manifest.validate(path.parent());if !problems.is_empty(){return Err(format!("Manifest validation: {problems:?}"))}Ok(manifest)}
fn main()->ExitCode{
 let args:Vec<_>=std::env::args_os().collect();
 if args.get(1).is_some_and(|a|a=="--check-manifest"){let Some(path)=args.get(2)else{eprintln!("Provide manifest path");return ExitCode::FAILURE};return match check_manifest(Path::new(path)){Ok(_)=>{println!("Native service manifest: PASS");ExitCode::SUCCESS},Err(e)=>{eprintln!("{e}");ExitCode::FAILURE}}}
 let env=PluginEnv::from_env();
 let root=if std::env::var_os("GMX_PLUGIN_ROOT").is_some(){
    env.root
}else{
    match std::env::current_exe().ok().and_then(|p|p.parent()?.parent().map(Path::to_path_buf)){
        Some(root)=>root,
        None=>return ExitCode::FAILURE
    }
};
let manifest=match check_manifest(&root.join("gmx-plugin.toml")){Ok(m)=>m,Err(_)=>return ExitCode::FAILURE};
 match runtime::run(&manifest,ServiceHandler(DirectorService::new(root))){Ok(())=>ExitCode::SUCCESS,Err(_)=>ExitCode::FAILURE}
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn explicit_arming(){
  assert!(parse(json!({})).is_err());
  assert!(parse(json!({"source":"camera-1"})).is_err());
  assert!(!parse(json!({"enable":false,"source":"camera-1"})).unwrap().enable);
  assert!(parse(json!({"enable":true,"source":"camera-1","seconds":180})).unwrap().enable);
 }
 #[test]fn rejects_bad_input(){
  assert!(parse(json!({"enable":true,"source":"camera-1","seconds":28801})).is_err());
  assert!(parse(json!({"enable":true,"source":"camera-1","roi":[0.9,0.2,0.1,0.7]})).is_err());
  assert!(parse(json!({"enable":false,"source":"camera-1","fixed_roi":true})).is_err());
 }
 #[test]fn source_must_be_explicit_and_valid(){
  assert!(parse(json!({"enable":false})).is_err());
  assert_eq!(parse(json!({"enable":false,"source":"usb-camera.1"})).unwrap().source,"usb-camera.1");
  for source in ["","..","../camera","http://localhost","cam?x=1","camera 1"] {
    assert!(parse(json!({"enable":false,"source":source})).is_err());
  }
 }
 #[test]fn continuous_duration_is_bounded(){
  for seconds in [30,600,5400,28800] {
    assert_eq!(parse(json!({"enable":true,"source":"camera-1","seconds":seconds})).unwrap().seconds, seconds);
  }
  for seconds in [0,29,28801] {
    assert!(parse(json!({"enable":true,"source":"camera-1","seconds":seconds})).is_err());
  }
 }
 #[test]fn qa_disconnect_is_explicit_and_bounded(){
  assert!(!parse(json!({"enable":true,"source":"camera-1"})).unwrap().qa_disconnect);
  assert_eq!(parse(json!({"enable":true,"source":"camera-1","seconds":180,"qa_disconnect":true})).is_ok(),cfg!(feature="qa-recovery"));
  assert!(parse(json!({"enable":false,"source":"camera-1","seconds":180,"qa_disconnect":true})).is_err());
  assert!(parse(json!({"enable":true,"source":"camera-1","seconds":30,"qa_disconnect":true})).is_err());
  assert!(parse(json!({"enable":true,"source":"camera-1","seconds":600,"qa_disconnect":true})).is_err());
  assert!(parse(json!({"enable":true,"source":"camera-1","seconds":180,"qa_disconnect":"true"})).is_err());
 }
 #[test]fn manifest_is_service(){let path=Path::new(env!("CARGO_MANIFEST_DIR")).join("native_bundle/gmx-plugin.toml");let m=check_manifest(&path).unwrap();assert_eq!(m.provides[0].kind,"service");assert_eq!(m.plugin.core_scopes,vec!["read","operate"]);assert!(!m.tools[0].model_invocable);}
}
