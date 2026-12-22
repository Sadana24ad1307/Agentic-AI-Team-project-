//! Geometric stage selection, track association and framing from V3.
use serde::Serialize;
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Rect { pub x1:f32,pub y1:f32,pub x2:f32,pub y2:f32 }
impl Rect {
    pub fn width(self)->f32 { self.x2-self.x1 }
    pub fn height(self)->f32 { self.y2-self.y1 }
    pub fn center(self)->(f32,f32) { ((self.x1+self.x2)/2.0,(self.y1+self.y2)/2.0) }
    pub fn area(self)->f32 { self.width().max(0.0)*self.height().max(0.0) }
    pub fn full(w:u32,h:u32)->Self { Self{x1:0.0,y1:0.0,x2:w as f32,y2:h as f32} }
    pub fn rounded(self)->Self { Self{x1:self.x1.round(),y1:self.y1.round(),x2:self.x2.round(),y2:self.y2.round()} }
    pub fn shift(self,x:f32,y:f32)->Self { Self{x1:self.x1+x,y1:self.y1+y,x2:self.x2+x,y2:self.y2+y} }
    pub fn lerp(self,b:Self,a:f32)->Self { Self{x1:self.x1+(b.x1-self.x1)*a,y1:self.y1+(b.y1-self.y1)*a,x2:self.x2+(b.x2-self.x2)*a,y2:self.y2+(b.y2-self.y2)*a} }
}
#[derive(Clone, Copy, Debug,Serialize)]
pub struct Detection { pub rect:Rect,pub confidence:f32 }
pub fn iou(a:Rect,b:Rect)->f32 {
    let overlap=Rect{x1:a.x1.max(b.x1),y1:a.y1.max(b.y1),x2:a.x2.min(b.x2),y2:a.y2.min(b.y2)}.area();
    overlap/(a.area()+b.area()-overlap).max(1.0)
}

pub fn select_stage(detections:&[Detection],w:u32,h:u32,roi:Option<Rect>)->Vec<Detection> {
    let (w,h)=(w as f32,h as f32);
    let mut candidates:Vec<(Detection,f32,f32)>=detections.iter().filter_map(|d| {
        let b=d.rect; let bh=b.height()/h; let bw=b.width()/w;
        let ax=b.center().0/w; let ay=(b.y1+0.12*b.height())/h;
        if d.confidence<0.25 || bh<0.16 || bw<0.04 || !(0.0..=0.66).contains(&ay) { return None; }
        if let Some(r)=roi {if ax<r.x1 || ax>r.x2 || ay<r.y1 || ay>r.y2 { return None; }}
        Some((*d,bh,ay))
    }).collect();
    let biggest=candidates.iter().map(|x|x.1).fold(0.0f32,f32::max);
    candidates.retain(|x|x.1>=0.16f32.max(biggest*0.42));
    let first=candidates.iter().map(|x|x.2).fold(f32::INFINITY,f32::min);
    let band=if roi.is_some(){0.16}else{0.13};
    candidates.into_iter().filter(|x| x.2<=first+band).map(|x|x.0).collect()
}

#[derive(Clone, Debug)]
struct Track { bbox:Rect,smooth:Rect,vx:f32,vy:f32,last:f64,hits:u32 }
#[derive(Clone,Copy,Debug,Serialize)]
pub struct Visible {pub id:u64,pub rect:Rect,pub confidence:f32}
#[derive(Default)]
pub struct Tracker { tracks:BTreeMap<u64,Track>,next_id:u64 }
impl Tracker {
    pub fn clear(&mut self){self.tracks.clear();}
    pub fn update(&mut self,boxes:&[Detection],now:f64)->Vec<Visible> {
        self.tracks.retain(|_,t|now-t.last<=0.8);
        let mut costs=Vec::new();
        for (&id,t) in &self.tracks {
            let dt=(now-t.last).clamp(0.0,0.35) as f32;
            let p=t.bbox.shift(t.vx*dt,t.vy*dt);
            for (j,b) in boxes.iter().enumerate() {
                let (px,py)=p.center(); let (qx,qy)=b.rect.center();
                let distance=(px-qx).hypot(py-qy)/25.0f32.max(p.height()).max(b.rect.height());
                let ov=iou(p,b.rect);
                if ov>=0.12 || distance<=0.38 {costs.push((1.0-ov+0.5*distance,id,j));}
            }
        }
        costs.sort_by(|a,b|a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut assigned=BTreeMap::new();let mut used=BTreeSet::new();
        for (_,id,j) in costs {if !used.contains(&id)&&!assigned.contains_key(&j){used.insert(id);assigned.insert(j,id);}}
        let mut visible=Vec::new();
        for (j,b) in boxes.iter().enumerate(){
            let id=if let Some(&id)=assigned.get(&j){
                let t=self.tracks.get_mut(&id).unwrap(); let dt=(now-t.last).max(0.02) as f32;
                let (x,y)=t.bbox.center();let (nx,ny)=b.rect.center();
                t.vx=0.6*t.vx+0.4*(nx-x)/dt;t.vy=0.6*t.vy+0.4*(ny-y)/dt;
                t.smooth=t.smooth.lerp(b.rect,0.35);t.bbox=b.rect;t.last=now;t.hits+=1;id
            }else{self.next_id+=1;let id=self.next_id;self.tracks.insert(id,Track{bbox:b.rect,smooth:b.rect,vx:0.0,vy:0.0,last:now,hits:1});id};
            let t=&self.tracks[&id];
            if t.hits>=3{visible.push(Visible{id,rect:t.smooth,confidence:b.confidence});}
        }
        visible.sort_by_key(|v|v.id);visible
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
pub enum Mode { Wide,Two,Close }
pub fn crop_for(tracks:&[Visible],w:u32,h:u32)->(Mode,Rect){
    if tracks.is_empty()||tracks.len()>=3{return (Mode::Wide,Rect::full(w,h));}
    let mode=if tracks.len()==1{Mode::Close}else{Mode::Two};
    let mut l=f32::INFINITY;let mut t=f32::INFINITY;let mut r=f32::NEG_INFINITY;let mut b=f32::NEG_INFINITY;
    let mut heights=Vec::new();
    for v in tracks{let q=v.rect;let bh=q.height();heights.push(bh);l=l.min(q.x1);t=t.min(q.y1);r=r.max(q.x2);b=b.max(q.y1+if mode==Mode::Close{0.52*bh}else{0.66*bh});}
    heights.sort_by(f32::total_cmp);let n=heights.len();let typical=if n%2==0{(heights[n/2-1]+heights[n/2])/2.0}else{heights[n/2]};
    l-=0.07*(r-l);r+=0.075*(r-l);t-=0.075*typical;b+=0.035*typical;
    let (w,h)=(w as f32,h as f32);let aspect=w/h;
    let cw=w.min((0.40*w).max(r-l).max((b-t)*aspect));let ch=cw/aspect;
    let x=((l+r-cw)/2.0).clamp(0.0,(w-cw).max(0.0));let y=((t+b-ch)/2.0).clamp(0.0,(h-ch).max(0.0));
    (mode,Rect{x1:x,y1:y,x2:(x+cw).min(w),y2:(y+ch).min(h)})
}
pub struct Planner{mode:Mode,candidate:Mode,since:f64,last_valid:f64,last_time:f64,rect:Option<Rect>}
impl Default for Planner {fn default()->Self{Self{mode:Mode::Wide,candidate:Mode::Wide,since:0.0,last_valid:0.0,last_time:0.0,rect:None}}}
impl Planner {
    pub fn reset(&mut self,now:f64,w:u32,h:u32){self.mode=Mode::Wide;self.candidate=Mode::Wide;self.since=now;self.last_valid=now;self.last_time=now;self.rect=Some(Rect::full(w,h));}
    pub fn update(&mut self,tracks:&[Visible],w:u32,h:u32,now:f64,safe:bool)->(Mode,Rect,bool){
        if self.rect.is_none(){self.reset(now,w,h);}
        if !tracks.is_empty(){self.last_valid=now;}
        if safe||(tracks.is_empty()&&now-self.last_valid>=1.1){self.reset(now,w,h);return(self.mode,self.rect.unwrap(),true);}
        if tracks.is_empty(){self.since=now;return(self.mode,self.rect.unwrap(),false);}
        let (proposed,target)=crop_for(tracks,w,h);
        if proposed!=self.candidate{self.candidate=proposed;self.since=now;}
        if proposed!=self.mode{
            let wait=if proposed==Mode::Wide{1.2}else{2.0};
            if now-self.since<wait{return(self.mode,self.rect.unwrap(),false);}
            self.mode=proposed;self.rect=Some(target);
        }else{let dt=(now-self.last_time).clamp(0.01,0.4);let a=(1.0-(-dt/0.38).exp()) as f32;self.rect=Some(self.rect.unwrap().lerp(target,a));}
        self.last_time=now;if self.mode==Mode::Wide{self.rect=Some(Rect::full(w,h));}
        (self.mode,self.rect.unwrap(),true)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn detection(x:f32,y:f32,w:f32,h:f32)->Detection{Detection{rect:Rect{x1:x,y1:y,x2:x+w,y2:y+h},confidence:0.9}}
    #[test]fn stage_filters_small_portrait_and_audience(){let a=detection(100.0,80.0,100.0,240.0);let b=detection(300.0,90.0,100.0,230.0);let portrait=detection(550.0,40.0,20.0,40.0);let audience=detection(200.0,250.0,90.0,95.0);assert_eq!(select_stage(&[a,b,portrait,audience],640,360,None).len(),2);}
    #[test]fn stable_ids_require_three_hits(){let mut t=Tracker::default();let a=detection(80.0,80.0,100.0,220.0);assert!(t.update(&[a],0.0).is_empty());assert!(t.update(&[a],0.1).is_empty());let v=t.update(&[a],0.2);assert_eq!(v.len(),1);let id=v[0].id;let mut moved=a;moved.rect=moved.rect.shift(4.0,0.0);assert_eq!(t.update(&[moved],0.3)[0].id,id);assert!(t.update(&[moved],1.5).is_empty());}
    #[test]fn planner_dwell_and_wide_fallback(){let q=Visible{id:1,rect:detection(250.0,50.0,100.0,260.0).rect,confidence:0.9};let mut p=Planner::default();assert_eq!(p.update(&[q],640,360,0.0,false).0,Mode::Wide);let (m,r,ready)=p.update(&[q],640,360,2.1,false);assert!(ready);assert_eq!(m,Mode::Close);assert!((r.width()/r.height()-640.0/360.0).abs()<0.001);assert!(r.width()<640.0);assert_eq!(p.update(&[q],640,360,2.2,true).0,Mode::Wide);}
}
