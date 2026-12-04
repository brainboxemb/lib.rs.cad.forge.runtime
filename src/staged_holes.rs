//! Strict literal top-hole geometry on one existing rectangular Box.
//! No native calls or publication authority.
use crate::staged_box::{BoxSpec, Failure, ReopenedBox, MAX_REQUEST, MAX_DIM, strict_object};
use serde_json::Value;
use std::f64::consts::PI;

pub(crate) const MAX_HOLES: usize = 8;
const MARGIN: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq)]
pub struct TopHole {
    target: String,
    position: [f64;3],
    diameter: f64,
    countersink: Option<f64>,
}

impl TopHole {
    pub fn target(&self) -> &str { &self.target }
    pub fn position(&self) -> [f64;3] { self.position }
    pub fn diameter(&self) -> f64 { self.diameter }
    /// Outer diameter for a 90 degree countersink.
    pub fn countersink(&self) -> Option<f64> { self.countersink }
    fn outer_radius(&self) -> f64 { self.countersink.unwrap_or(self.diameter)/2.0 }
}

/// One existing literal Box and confirmed disjoint through holes.
pub(crate) struct HoleTable {
    spec: BoxSpec,
    confirmed: Vec<(TopHole,u64)>,
}

impl HoleTable {
    pub(crate) fn new(spec: BoxSpec) -> Self {
        Self { spec, confirmed: Vec::new() }
    }

    pub(crate) fn is_empty(&self) -> bool { self.confirmed.is_empty() }

    pub(crate) fn prepare(&self, raw: &[u8]) -> Result<TopHole,Failure> {
        if raw.len()>MAX_REQUEST || self.confirmed.len()>=MAX_HOLES { return Err(Failure::Quota); }
        let p=strict_object(raw).ok_or(Failure::Policy)?;
        let targets=p.get("targets").and_then(Value::as_array).ok_or(Failure::Policy)?;
        if targets.len()!=1||targets[0].as_str()!=Some(self.spec.body_name.as_str())
            || p.get("direction").and_then(triple)!=Some([0.,0.,-1.]) {
            return Err(Failure::Policy);
        }
        let position=p.get("position").and_then(triple).ok_or(Failure::Policy)?;
        let diameter=p.get("diameter").and_then(Value::as_f64).filter(|n|valid_length(*n))
            .ok_or(Failure::Policy)?;
        let countersink=match p.get("type"){
            None if p.len()==4=>None,
            Some(v) if p.len()==7 && v.as_str()==Some("countersink")
                && p.get("cs_angle").and_then(Value::as_f64)==Some(90.0)=>{
                Some(p.get("cs_diameter").and_then(Value::as_f64)
                    .filter(|n|valid_length(*n)&&*n>diameter).ok_or(Failure::Policy)?)
            },
            _=>return Err(Failure::Policy),
        };
        let hole=TopHole{target:self.spec.body_name.clone(),position,diameter,countersink};
        self.check(&hole)?;
        Ok(hole)
    }

    pub(crate) fn confirm(&mut self, hole: TopHole, raw: &[u8]) -> Result<(),Failure>{
        self.check(&hole)?;
        if raw.len()>MAX_REQUEST{return Err(Failure::Quota);}
        let reply=strict_object(raw).ok_or(Failure::Host)?;
        let feature=reply.get("feature").and_then(Value::as_u64).ok_or(Failure::Host)?;
        if reply.len()!=5
            || reply.get("created_bodies")!=Some(&serde_json::json!([]))
            || reply.get("removed_bodies")!=Some(&serde_json::json!([]))
            || reply.get("changed_bodies")!=Some(&serde_json::json!([self.spec.body_name]))
            || reply.get("bodies")!=Some(&serde_json::json!([self.spec.body_name]))
            || self.confirmed.iter().any(|(_,id)|*id==feature) {
            return Err(Failure::Host);
        }
        self.confirmed.push((hole,feature));
        Ok(())
    }

    pub(crate) fn expected_volume(&self)->f64{
        let removed:f64=self.confirmed.iter().map(|(h,_)|{
            let r=h.diameter/2.;
            let big=h.outer_radius();
            let depth=big-r;
            PI*(r*r*(self.spec.height-depth)+depth*(r*r+r*big+big*big)/3.)
        }).sum();
        self.spec.length*self.spec.width*self.spec.height-removed
    }

    pub(crate) fn matches(&self, measured:&ReopenedBox)->bool{
        let close=|a:f64,b:f64|a.is_finite()&&(a-b).abs()<=1e-6_f64.max(b.abs()*1e-8);
        let dims=[self.spec.length,self.spec.width,self.spec.height];
        let volume=self.expected_volume();
        !self.is_empty()&&volume.is_finite()&&volume>0.0&&measured.body_count==1
            &&measured.closed&&measured.body_name==self.spec.body_name
            &&close(measured.volume_mm3,volume)
            &&(0..3).all(|i|close(measured.min[i],self.spec.corner[i])
                &&close(measured.max[i],self.spec.corner[i]+dims[i]))
    }

    fn check(&self,hole:&TopHole)->Result<(),Failure>{
        if self.confirmed.len()>=MAX_HOLES{return Err(Failure::Quota);}
        let [x,y,z]=hole.position;
        let r=hole.outer_radius();
        let [left,front,bottom]=self.spec.corner;
        if hole.target!=self.spec.body_name||!valid_length(hole.diameter)
            ||!r.is_finite()||r<hole.diameter/2.
            ||hole.countersink.is_some_and(|d|!valid_length(d)||d<=hole.diameter
                ||r-hole.diameter/2.>=self.spec.height-MARGIN)
            ||(z-(bottom+self.spec.height)).abs()>MARGIN
            ||x-r<=left+MARGIN||x+r>=left+self.spec.length-MARGIN
            ||y-r<=front+MARGIN||y+r>=front+self.spec.width-MARGIN
            ||self.confirmed.iter().any(|(other,_)|
                (x-other.position[0]).hypot(y-other.position[1])<=r+other.outer_radius()+MARGIN){
            return Err(Failure::Policy);
        }
        Ok(())
    }
}

fn valid_length(v:f64)->bool{v.is_finite()&&v>0.&&v<=MAX_DIM}

fn triple(v:&Value)->Option<[f64;3]>{
    let a=v.as_array()?;
    if a.len()!=3{return None;}
    let p=[a[0].as_f64()?,a[1].as_f64()?,a[2].as_f64()?];
    p.iter().all(|n|n.is_finite()).then_some(p)
}

#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    fn table()->HoleTable{
        HoleTable::new(BoxSpec{length:80.,width:40.,height:10.,corner:[-40.,-20.,-5.],body_name:"Plate".into()})
    }
    fn request(x:f64,y:f64)->Value{
        json!({"targets":["Plate"],"position":[x,y,5.],"direction":[0,0,-1],"diameter":6,
            "type":"countersink","cs_diameter":12,"cs_angle":90})
    }
    fn ack(feature:u64)->Vec<u8>{
        serde_json::to_vec(&json!({"created_bodies":[],"changed_bodies":["Plate"],"removed_bodies":[],
            "bodies":["Plate"],"feature":feature})).unwrap()
    }
    #[test]
    fn four_distinct_countersinks_preserve_bbox(){
        let mut t=table();
        for (i,(x,y)) in [(-30.,-10.),(30.,-10.),(-30.,10.),(30.,10.)].into_iter().enumerate(){
            let h=t.prepare(&serde_json::to_vec(&request(x,y)).unwrap()).unwrap();
            assert_eq!(h.countersink(),Some(12.));
            t.confirm(h,&ack(i as u64)).unwrap();
        }
        let volume=32000.-504.*PI;
        assert!((t.expected_volume()-volume).abs()<1e-8);
        let mut actual=ReopenedBox{body_count:1,closed:true,body_name:"Plate".into(),volume_mm3:volume,
            min:[-40.,-20.,-5.],max:[40.,20.,5.]};
        assert!(t.matches(&actual));
        actual.volume_mm3+=1.;
        assert!(!t.matches(&actual));
    }
    #[test]
    fn denies_wrong_geometry_schema_and_overlap(){
        let mut t=table();
        let raw=serde_json::to_vec(&request(0.,0.)).unwrap();
        let h=t.prepare(&raw).unwrap();
        t.confirm(h,&ack(1)).unwrap();
        assert_eq!(t.prepare(&raw).unwrap_err(),Failure::Policy);
        for (field,v) in [
            ("targets",json!(["Other"])),("position",json!([35,0,5])),
            ("position",json!([20,0,-5])),("direction",json!([0,0,1])),
            ("diameter",json!("hole_d")),("cs_angle",json!(60)),
            ("cs_diameter",json!(30)),("cs_diameter",json!(6)),("depth",json!(4)),
        ]{
            let mut r=request(20.,0.);
            r[field]=v;
            assert_eq!(t.prepare(&serde_json::to_vec(&r).unwrap()).unwrap_err(),Failure::Policy,"{field}");
        }
        let h=t.prepare(&serde_json::to_vec(&request(20.,0.)).unwrap()).unwrap();
        assert_eq!(t.confirm(h.clone(),&ack(1)),Err(Failure::Host));
        assert_eq!(t.confirm(h,&ack(2)),Ok(()));
    }
    #[test]
    fn eight_hole_quota_and_duplicate_feature_are_strict(){
        let mut t=table();
        for (i,(x,y)) in [(-30.,-10.),(-10.,-10.),(10.,-10.),(30.,-10.),
                           (-30.,10.),(-10.,10.),(10.,10.),(30.,10.)].into_iter().enumerate(){
            let h=t.prepare(&serde_json::to_vec(&request(x,y)).unwrap()).unwrap();
            t.confirm(h,&ack(i as u64)).unwrap();
        }
        assert_eq!(t.prepare(&serde_json::to_vec(&request(0.,0.)).unwrap()).unwrap_err(),Failure::Quota);
        assert!((t.expected_volume()-(32000.-1008.*PI)).abs()<1e-8);
    }
    #[test]
    fn simple_through_hole_and_unique_ack(){
        let mut t=table();
        let h=t.prepare(br#"{"targets":["Plate"],"position":[0,0,5],"direction":[0,0,-1],"diameter":6}"#).unwrap();
        assert_eq!(h.countersink(),None);
        assert_eq!(t.confirm(h.clone(),b"{}"),Err(Failure::Host));
        assert!(t.is_empty());
        t.confirm(h,&ack(1)).unwrap();
        assert!((t.expected_volume()-(32000.-90.*PI)).abs()<1e-8);
    }
}
