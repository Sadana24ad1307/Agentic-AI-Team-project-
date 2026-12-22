//! Native service worker: same validated stage2 pipeline; explicit tool starts it.
use crate::{detector::Detector,geometry::{select_stage,Tracker,Planner,Rect,Mode,Visible},control::{Director,Log,Result,Shared,bind_cancel},live::Stream};
use serde_json::json;
use std::{path::PathBuf,sync::{Arc,atomic::{AtomicBool,Ordering}},thread,time::{Duration,Instant}};
fn diff(a:&[u8],b:&[u8])->f64{if a.len()!=b.len()||a.is_empty(){return 255.0}a.iter().zip(b).map(|(x,y)|x.abs_diff(*y)as u64).sum::<u64>()as f64/a.len()as f64}
// Recovery is separately bounded even if intermittent frames briefly return.
const INITIAL_FRAME_TIMEOUT: f64 = 30.0;
const RECOVERY_TIMEOUT: f64 = 120.0;
const RECOVERY_STABLE_SECONDS: f64 = 2.0;
fn recovery_ready(since: &mut Option<f64>, now: f64, eligible: bool) -> bool {
    if !eligible { *since = None; return false; }
    now - *since.get_or_insert(now) >= RECOVERY_STABLE_SECONDS
}
pub fn run(model:PathBuf,dll:PathBuf,source:String,width:u32,seconds:f64,mut roi:Option<Rect>,fixed:bool,enable:bool,qa_disconnect:bool,stop:Arc<AtomicBool>,shared:Shared)->Result<()>{
 bind_cancel(stop.clone());let mut arm_pending=enable;
 let mut detector=Detector::new(&model,&dll,0.25)?;
 let mut log=Log::new(shared)?;let start=Instant::now();log.write("session_started",json!({"source":source,"mode":"READ ONLY","width":width,"seconds":seconds,"fixed_roi":fixed,"native":true,"recovery_policy":"bounded-120s-v1","qa_disconnect":qa_disconnect}))?;
 let initial=Director::new(&source,&mut log)?;initial.preflight(&mut log)?;let mut director:Option<Director>=Some(initial);let mut stream=Stream::start(source.clone(),width);let mut tracker=Tracker::default();let mut planner=Planner::default();
 let mut previous:Option<Vec<u8>>=None;let mut motion_ref:Option<Vec<u8>>=None;let mut last_size=None;let mut generation=None;let mut last_seq=0u64;let mut count=0u64;let mut inference_sum=0.0;let mut motion_at=0.0;let mut cut_until=0.0;let mut stable_since=None;let mut last_count=None;let mut last_stage=0.0;let mut resume_since=None;let mut pending_resume=false;let mut recovery_started:Option<f64>=None;let mut reset_after_gap=false;let mut last_retry=0u64;let mut recovery_ids:Vec<u64>=Vec::new();let mut tracks:Vec<Visible>=Vec::new();let mut frame_static=true;let mut hold=true;let mut last_report=-10.0;let mut last_good=0.0;let mut exit_reason="duration reached".to_owned();let mut qa_sent=false;
 let result=(||->Result<()>{loop{if stop.load(Ordering::Acquire){exit_reason="operator stop".into();break}let now=start.elapsed().as_secs_f64();if seconds>0.0&&now>=seconds{if pending_resume{return Err("Session ended before source recovery verified; manual rearm required".into())}if count==0||now-last_good>=2.0{return Err("Session ended without fresh decodable frames".into())}if arm_pending{return Err("Session ended before automation could be safely armed".into())}break}
 // Opt-in only: after a verified initial Programme take, close the reader once.
 if cfg!(feature="qa-recovery")&&qa_disconnect&&!qa_sent&&now>=15.0&&director.as_ref().is_some_and(|d|d.enabled&&d.expected_mode.is_some()){
    log.write("qa_disconnect_requested",json!({"elapsed_seconds":now,"method":"close own MJPEG response; no source or Programme change"}))?;
    stream.request_qa_disconnect();qa_sent=true;
 }
 let (frame,error,retry)=stream.latest();if retry.attempt>last_retry{last_retry=retry.attempt;log.write("mjpeg_retry",json!({"attempt":retry.attempt,"backoff_seconds":retry.delay_seconds,"reason":retry.reason}))?;}if let Some(error)=error{return Err(error)}
 let fresh=frame.as_ref().is_some_and(|f|f.at.elapsed().as_secs_f64()<2.0);if pending_resume&&now-last_good>=1.0{resume_since=None;}
 if !fresh || (last_size.is_some() && now-last_good>=2.0) {
    stable_since=None;last_count=None;resume_since=None;reset_after_gap=last_size.is_some();
    if let Some(d)=director.as_mut(){if d.enabled{d.pause("Source stalled; stop writes",&mut log)?;pending_resume=true;recovery_started=Some(now);log.write("recovery_waiting",json!({"reason":"No fresh decodable frame","timeout_seconds":RECOVERY_TIMEOUT}))?;}}
 }
 if recovery_started.is_some_and(|since|now-since>=RECOVERY_TIMEOUT){return Err("Source recovery deadline expired; manual rearm required".into())}
 let no_frame_limit=if last_size.is_none(){INITIAL_FRAME_TIMEOUT}else{RECOVERY_TIMEOUT};
 if now-last_good>no_frame_limit{return Err(format!("No decodable fresh frames for {no_frame_limit} seconds"))}
 if let Some(f)=frame.as_ref().filter(|f|fresh&&f.seq!=last_seq){last_seq=f.seq;match image::load_from_memory(&f.jpeg){Err(_)=>{},Ok(image)=>{let image=image.to_rgb8();let size=image.dimensions();let (w,h)=size;last_good=now;let small=image::imageops::resize(&image,48,27,image::imageops::FilterType::Triangle).into_raw();let reconnect=generation.is_some_and(|g|g!=f.generation);let gap=reset_after_gap;reset_after_gap=false;let cut=gap||previous.as_ref().is_some_and(|p|diff(p,&small)>24.0)||last_size.is_some_and(|s|s!=size)||reconnect;
 if motion_ref.as_ref().map_or(true,|r|diff(r,&small)>0.12){motion_at=now;motion_ref=Some(small.clone());}if cut{tracker.clear();planner.reset(now,w,h);if !fixed{roi=None;}stable_since=None;last_count=None;resume_since=None;last_stage=now;cut_until=now+2.5;motion_ref=Some(small.clone());
    if reconnect||gap{if let Some(d)=director.as_mut(){if d.enabled{d.pause("Stream connection changed",&mut log)?;pending_resume=true;recovery_started=Some(now);log.write("recovery_waiting",json!({"reason":"Connection changed","timeout_seconds":RECOVERY_TIMEOUT}))?;}}}
    // During recovery a new connection/cut alone is not proof of moving video.
    motion_at=if pending_resume{now-5.0}else{now};
    log.write("shot_change",json!({"reason":if reconnect{"reconnection"}else if gap{"source gap"}else{"camera cut/size change"},"fallback":"Wide"}))?;
 }
 previous=Some(small);last_size=Some(size);generation=Some(f.generation);
 let (raw,ms)=detector.detect(&image)?;count+=1;inference_sum+=ms;let mut boxes=select_stage(&raw,w,h,roi);if !boxes.is_empty(){last_stage=now;}else if roi.is_some()&&!fixed&&now-last_stage>2.0{roi=None;tracker.clear();planner.reset(now,w,h);boxes=select_stage(&raw,w,h,None);last_stage=now;cut_until=now+2.5;resume_since=None;log.write("stage_reestimated",json!({"reason":"ROI no longer matches"}))?;}
 tracks=tracker.update(&boxes,now);if last_count!=Some(tracks.len()){last_count=Some(tracks.len());resume_since=None;stable_since=if tracks.is_empty(){None}else{Some(now)};}if tracks.is_empty(){stable_since=None;}
 frame_static=now-motion_at>4.0||f.at.elapsed().as_secs_f64()>1.0;hold=now<cut_until;let (mode,rect,ready)=planner.update(&tracks,w,h,now,frame_static||hold);
 if pending_resume&&director.is_some(){let mut ids=tracks.iter().map(|v|v.id).collect::<Vec<_>>();ids.sort_unstable();if ids!=recovery_ids{recovery_ids=ids;resume_since=None;}let eligible=!frame_static&&!hold&&!tracks.is_empty()&&f.at.elapsed().as_secs_f64()<1.0&&!stop.load(Ordering::Acquire);
    if recovery_ready(&mut resume_since,now,eligible){
        let d=director.as_mut().unwrap();
        match d.recover(&mut log){
            Ok(())=>{pending_resume=false;recovery_started=None;resume_since=None;},
            Err(e)=>{log.write("recovery_cancelled",json!({"reason":e}))?;d.pause("Manual rearm required",&mut log)?;return Err("Recovery identity or API verification failed; manual rearm required".into());}
        }
    }
 }
 if arm_pending&&!frame_static&&!hold&&!tracks.is_empty()&&stable_since.is_some_and(|s|now-s>=1.0)&&!stop.load(Ordering::Acquire){arm_pending=false;let armed=(||->Result<Director>{let mut d=Director::new(&source,&mut log)?;d.arm(&mut log)?;Ok(d)})();match armed{Ok(d)=>director=Some(d),Err(e)=>{log.write("arm_failed",json!({"message":e}))?;return Err(e);}}}
 if let Some(d)=director.as_mut(){if d.enabled&&!stop.load(Ordering::Acquire)&&f.at.elapsed().as_secs_f64()<1.0{let op=(||->Result<()>{if ready{let force=(frame_static||hold)&&d.expected_mode!=Some(Mode::Wide);d.apply(mode,rect,w,h,if frame_static||hold{"Wide safeguard"}else{"Stable AI tracking"},force,&mut log)?;}else{d.poll_if_due(&mut log)?;}d.snapshot_tick(&mut log)})();if let Err(e)=op{if stop.load(Ordering::Acquire){exit_reason="operator stop".into();break}d.pause("API verification failed; no further writes",&mut log)?;log.write("control_error",json!({"message":e}))?;return Err(e);}}}
 if now-last_report>=5.0{let enabled=director.as_ref().is_some_and(|d|d.enabled);let verified=director.as_ref().and_then(|d|d.expected_mode);log.write("status",json!({"frames":count,"raw":raw.len(),"stage":boxes.len(),"tracked":tracks.len(),"track_ids":tracks.iter().map(|v|v.id).collect::<Vec<_>>(),"plan":mode,"crop":rect,"verified":verified,"automation":if enabled{"AUTO ON"}else if pending_resume{"RECOVERY WAIT"}else{"READ ONLY"},"fps":count as f64/now.max(0.01),"inference_ms":ms,"static":frame_static,"cut_hold":hold}))?;last_report=now;}
 }}}
 if !fresh&&now-last_report>=5.0{log.write("waiting_for_frames",json!({"frames":count}))?;last_report=now;}
 thread::sleep(Duration::from_millis(8));}Ok(())})();
 if let Some(d)=director.as_mut(){let _=d.pause("Runtime stopping",&mut log);}stream.stop();if let Err(e)=&result{let _=log.write("runtime_stop",json!({"message":e}));}let _=log.write("stopped",json!({"reason":if result.is_ok(){exit_reason}else{"error".into()},"frames":count,"elapsed_seconds":start.elapsed().as_secs_f64(),"mean_inference_ms":if count>0{inference_sum/count as f64}else{0.0},"note":"No further writes; Programme left as-is"}));result
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    #[test]
    fn stable_recovery_requires_two_continuous_seconds() {
        let mut since = None;
        assert!(!recovery_ready(&mut since, 10.0, true));
        assert!(!recovery_ready(&mut since, 11.9, true));
        assert!(recovery_ready(&mut since, 12.0, true));
    }
    #[test]
    fn unstable_or_missing_frames_reset_the_recovery_gate() {
        let mut since = None;
        assert!(!recovery_ready(&mut since, 10.0, true));
        assert!(!recovery_ready(&mut since, 12.0, false));
        assert_eq!(since, None);
        assert!(!recovery_ready(&mut since, 20.0, true));
        assert!(recovery_ready(&mut since, 22.0, true));
    }
}
