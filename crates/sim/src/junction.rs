//! Shared at-grade junction and road-bend geometry.
use crate::roads::{JunctionTriangle, Roads};
use crate::terrain::Terrain;

const CORNER_RADIUS: f32 = 3.0;
const MAX_TRIM_SHARE: f32 = 0.55;
const BEND_MIN_DEGREES: f32 = 0.005;
const CORNER_STEPS: usize = 32;
const LANE_STEPS: usize = 12;
type P = [f32; 2];
fn add(a:P,b:P)->P{[a[0]+b[0],a[1]+b[1]]}
fn sub(a:P,b:P)->P{[a[0]-b[0],a[1]-b[1]]}
fn mul(a:P,s:f32)->P{[a[0]*s,a[1]*s]}
fn dot(a:P,b:P)->f32{a[0]*b[0]+a[1]*b[1]}
fn cross(a:P,b:P)->f32{a[0]*b[1]-a[1]*b[0]}
fn normal(d:P)->P{[-d[1],d[0]]}
fn meet(p:P,d:P,q:P,e:P)->Option<(f32,f32)>{
 let den=cross(d,e); if den.abs()<0.05{return None;} let r=sub(q,p);
 Some((cross(r,e)/den,cross(r,d)/den))
}
#[derive(Clone)]
struct Arm{
 seg:u32, dir:P, plus:f32, minus:f32, curb_plus:f32, curb_minus:f32, walk_plus:(f32,f32), walk_minus:(f32,f32),
 trim:f32, walk_plus_trim:f32, walk_minus_trim:f32, mouth:P, mouth_dir:P, mouth_left:P, mouth_miter_scale:f32, height:f32,
}
impl Arm{fn point(&self,o:f32)->P{add(self.mouth,mul(self.mouth_left,o*self.mouth_miter_scale))}}
#[derive(Clone,Debug,PartialEq)]
pub struct JunctionCorner{
 pub node_id:u32,
 pub road_start_segment:u32,
 pub road_end_segment:u32,
 pub road:Vec<[f32;3]>, pub curb_inner:Vec<[f32;3]>, pub walk_inner:Vec<[f32;3]>, pub walk_outer:Vec<[f32;3]>,
 pub curb_height:f32, pub curb_height_end:f32,
 pub curb_start_v:f32, pub curb_end_v:f32,
 pub curb_start_inner_u:f32, pub curb_start_outer_u:f32,
 pub curb_end_inner_u:f32, pub curb_end_outer_u:f32,
 pub walk_start_v:f32, pub walk_end_v:f32,
 pub walk_start_inner_u:f32, pub walk_start_outer_u:f32,
 pub walk_end_inner_u:f32, pub walk_end_outer_u:f32,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Turn{Left,Through,Right}
#[derive(Clone,Debug,PartialEq)]
pub struct LaneConnection{
 pub from_segment:u32,pub from_lane:u8,pub to_segment:u32,pub to_lane:u8,pub turn:Turn,
 pub points:Vec<[f32;3]>,
}
fn bezier(a:P,c:P,b:P,u:f32)->P{
 let v=1.0-u; add(add(mul(a,v*v),mul(c,2.0*v*u)),mul(b,u*u))
}
fn corner_curve(a:&Arm,ao:f32,b:&Arm,bo:f32)->Vec<[f32;3]>{
 let p0=a.point(ao); let p2=b.point(-bo);
 let chord=sub(p2,p0);
 let limit=2.0*(dot(chord,chord).sqrt()+a.trim+b.trim);
 let control=match meet(p0,mul(a.mouth_dir,-1.0),p2,mul(b.mouth_dir,-1.0)){
  Some((t,s)) if t>0.0&&t<limit&&s>0.0&&s<limit=>sub(p0,mul(a.mouth_dir,t)),
  _=>mul(add(p0,p2),0.5),
 };
 (0..=CORNER_STEPS).map(|i|{
  let u=i as f32/CORNER_STEPS as f32; let p=bezier(p0,control,p2,u);
  [p[0],a.height*(1.0-u)+b.height*u,p[1]]
 }).collect()
}
// Build a parallel curve at a signed outward distance from `base`.
// Positive distances move from the carriageway toward the sidewalk outer edge;
// negative distances move roadward. Returns None if offsetting folds a step.
fn offset_corner_curve(
 base:&[[f32;3]],start_dist:f32,end_dist:f32,start_outward:P,end_outward:P,
)->Option<Vec<[f32;3]>>{
 if base.len()<2{return None;}
 let norm=|v:P|->Option<P>{
  let len=dot(v,v).sqrt();
  if len>1e-5{Some([v[0]/len,v[1]/len])}else{None}
 };
 let outward_of=|a:[f32;3],b:[f32;3]|->Option<P>{
  let t=norm([b[0]-a[0],b[2]-a[2]])?;
  Some([t[1],-t[0]])
 };
 let mut out=Vec::with_capacity(base.len());
 let last=base.len()-1;
 for i in 0..base.len(){
  let u=i as f32/last as f32;
  let dist=start_dist+(end_dist-start_dist)*u;
  let n=if i==0{
   norm(start_outward).or_else(||outward_of(base[0],base[1]))?
  }else if i==last{
   norm(end_outward).or_else(||outward_of(base[last-1],base[last]))?
  }else{
   let n0=outward_of(base[i-1],base[i])?;
   let n1=outward_of(base[i],base[i+1])?;
   let bisector=norm(add(n0,n1)).unwrap_or(n0);
   let cos_half=dot(bisector,n0).abs();
   let miter=if cos_half>0.35{(1.0/cos_half).min(1.5)}else{1.0};
   mul(bisector,miter)
  };
  out.push([base[i][0]+n[0]*dist,base[i][1],base[i][2]+n[1]*dist]);
 }
 for i in 0..last{
  let bt=[base[i+1][0]-base[i][0],base[i+1][2]-base[i][2]];
  let ot=[out[i+1][0]-out[i][0],out[i+1][2]-out[i][2]];
  if dot(bt,ot)<=1e-6{return None;}
 }
 Some(out)
}
// Sidewalk returns use bounded cubic handles so shallow-angle connectors
// become nearly straight instead of following a distant tangent intersection.
fn sidewalk_curve(a:&Arm,ao:f32,b:&Arm,bo:f32)->Vec<[f32;3]>{
 let p0=a.point(ao); let p3=b.point(-bo);
 let chord=sub(p3,p0); let chord_len=dot(chord,chord).sqrt();
 let handle=(chord_len*0.32).min(CORNER_RADIUS*1.5).max(0.05);
 let p1=add(p0,mul(a.mouth_dir,-handle));
 let p2=add(p3,mul(b.mouth_dir,-handle));
 (0..=CORNER_STEPS).map(|i|{
  let u=i as f32/CORNER_STEPS as f32; let v=1.0-u;
  let p=add(add(mul(p0,v*v*v),mul(p1,3.0*v*v*u)),add(mul(p2,3.0*v*u*u),mul(p3,u*u*u)));
  [p[0],a.height*(1.0-u)+b.height*u,p[1]]
 }).collect()
}
fn shallow_sidewalk_extra(width_a:f32,width_b:f32,angle_degrees:f32)->f32{
 let half_angle=(angle_degrees.to_radians()*0.5).tan().max(0.05);
 (width_a.max(width_b)/half_angle).max(CORNER_RADIUS)
}
fn shifted_arm(a:&Arm,extra:f32)->Arm{
 let mut out=a.clone(); out.mouth=add(a.mouth,mul(a.mouth_dir,extra)); out
}
fn shifted_arm_with_frame(
    roads:&Roads,terrain:&Terrain,node_id:u32,arm:&Arm,extra:f32,
)->Arm{
    let mut out=shifted_arm(arm,extra);
    let Some(segment)=roads.get_segment(arm.seg) else{return out;};
    let at_a=segment.a==node_id;
    let current_distance=if at_a{arm.trim}else{segment.length-arm.trim};
    let distance=(if at_a{current_distance+extra}else{current_distance-extra})
        .clamp(0.0,segment.length);
    let (mouth,tangent,left,miter_scale)=roads.cross_section_frame(arm.seg,distance);
    out.mouth=mouth;
    out.mouth_dir=if at_a{tangent}else{mul(tangent,-1.0)};
    out.mouth_left=if at_a{left}else{mul(left,-1.0)};
    out.mouth_miter_scale=miter_scale;
    out.height=roads.height_at_distance(arm.seg,distance,terrain);
    out
}

fn convex_hull(mut pts:Vec<([f32;3],usize)>)->Vec<([f32;3],usize)>{
 pts.sort_by(|a,b|a.0[0].total_cmp(&b.0[0]).then(a.0[2].total_cmp(&b.0[2])));
 pts.dedup_by(|a,b|(a.0[0]-b.0[0]).abs()<1e-5&&(a.0[2]-b.0[2]).abs()<1e-5);
 if pts.len()<3{return Vec::new();}
 let xy=|p:&([f32;3],usize)|[p.0[0],p.0[2]];
 // First calculate a conventional strict convex hull. Reinsert boundary
 // samples afterward; changing the monotonic-chain turn rule directly can
 // duplicate shared corners where the lower and upper chains meet.
 let mut lower:Vec<([f32;3],usize)>=Vec::new();
 for p in &pts{
  while lower.len()>=2{
   let n=lower.len();
   if cross(sub(xy(&lower[n-1]),xy(&lower[n-2])),sub(xy(p),xy(&lower[n-1])))>1e-6{break;}
   lower.pop();
  }
  lower.push(*p);
 }
 let mut upper:Vec<([f32;3],usize)>=Vec::new();
 for p in pts.iter().rev(){
  while upper.len()>=2{
   let n=upper.len();
   if cross(sub(xy(&upper[n-1]),xy(&upper[n-2])),sub(xy(p),xy(&upper[n-1])))>1e-6{break;}
   upper.pop();
  }
  upper.push(*p);
 }
 if lower.len()<2||upper.len()<2{return Vec::new();}
 lower.pop();upper.pop();
 let mut corners=lower;
 corners.extend(upper);
 if corners.len()<3{return Vec::new();}

 let mut perimeter=Vec::new();
 for i in 0..corners.len(){
  let a=xy(&corners[i]);
  let b=xy(&corners[(i+1)%corners.len()]);
  let edge=sub(b,a);
  let edge_len2=dot(edge,edge);
  if edge_len2<=1e-10{continue;}
  let mut edge_points:Vec<(f32,([f32;3],usize))>=pts.iter().filter_map(|p|{
   let offset=sub(xy(p),a);
   let t=dot(offset,edge)/edge_len2;
   let distance=cross(edge,offset).abs()/edge_len2.sqrt();
   if t>=-1e-5&&t<1.0-1e-5&&distance<=1e-4{
    Some((t,*p))
   }else{None}
  }).collect();
  edge_points.sort_by(|x,y|x.0.total_cmp(&y.0));
  for (_,p) in edge_points{
   if perimeter.last().is_some_and(|last:&([f32;3],usize)|
    (last.0[0]-p.0[0]).abs()<1e-5&&(last.0[2]-p.0[2]).abs()<1e-5){continue;}
   perimeter.push(p);
  }
 }
 perimeter
}

#[cfg(test)]
mod boundary_tests {
    use super::*;

    #[test]
    fn convex_hull_preserves_collinear_points_on_multiple_edges_once() {
        let points = vec![
            ([0.0, 0.0, 0.0], 0),
            ([1.0, 0.0, 0.0], 1),
            ([2.0, 0.0, 0.0], 2),
            ([2.0, 0.0, 1.0], 3),
            ([2.0, 0.0, 2.0], 4),
            ([1.0, 0.0, 2.0], 5),
            ([0.0, 0.0, 2.0], 6),
            ([0.0, 0.0, 1.0], 7),
            ([1.0, 0.0, 1.0], 8),
            ([1.0, 0.0, 0.0], 9),
        ];
        let hull = convex_hull(points);
        for owner in [1usize, 3, 5, 7] {
            assert_eq!(hull.iter().filter(|(_, id)| *id == owner).count(), 1,
                "boundary sample {owner} must appear exactly once");
        }
        assert!(!hull.iter().any(|(_, owner)| *owner == 8),
            "interior points must not be promoted to the hull");
        assert_eq!(hull.iter().filter(|(p, _)| p[0] == 2.0 && p[2] == 2.0).count(), 1,
            "shared hull corners must not be duplicated");
        let area2:f32=(0..hull.len()).map(|i|{
            let a=xy_test(hull[i].0);
            let b=xy_test(hull[(i+1)%hull.len()].0);
            a[0]*b[1]-a[1]*b[0]
        }).sum();
        assert!(area2>0.0,"hull perimeter must retain counter-clockwise ordering");
    }

    fn xy_test(p:[f32;3])->[f32;2]{[p[0],p[2]]}

    #[test]
    fn convex_hull_rejects_fully_collinear_points() {
        let points=vec![
            ([0.0,0.0,0.0],0),([1.0,0.0,0.0],1),([2.0,0.0,0.0],2),
        ];
        assert!(convex_hull(points).is_empty());
    }

    fn test_arm(mouth:P,dir:P)->Arm{
        Arm{seg:0,dir,plus:2.0,minus:2.0,curb_plus:2.2,curb_minus:2.2,walk_plus:(2.0,4.0),walk_minus:(2.0,4.0),
            trim:3.0,walk_plus_trim:3.0,walk_minus_trim:3.0,mouth,mouth_dir:dir,mouth_left:normal(dir),mouth_miter_scale:1.0,height:0.0}
    }


    #[test]
    fn near_straight_bend_threshold_rejects_only_numerical_noise(){
        let mut roads=Roads::default();
        let west=roads.add_node([-30.0,0.0]);
        let bend=roads.add_node([0.0,0.0]);
        let angle=0.5f32.to_radians();
        let east=roads.add_node([30.0*angle.cos(),30.0*angle.sin()]);
        roads.add_segment(west,bend,0).unwrap();
        roads.add_segment(bend,east,0).unwrap();
        assert!(roads.junction_outline(bend).is_some(),"a visible shallow bend needs a shared patch");

        let mut small_bend=Roads::default();
        let west=small_bend.add_node([-30.0,0.0]);
        let bend=small_bend.add_node([0.0,0.0]);
        let angle=0.1f32.to_radians();
        let east=small_bend.add_node([30.0*angle.cos(),30.0*angle.sin()]);
        small_bend.add_segment(west,bend,0).unwrap();
        small_bend.add_segment(bend,east,0).unwrap();
        assert!(small_bend.junction_outline(bend).is_some(),
            "a 0.1 degree bend still needs a gap-filling patch");
        assert!(small_bend.is_two_arm_bend(bend));

        let mut almost_straight=Roads::default();
        let west=almost_straight.add_node([-30.0,0.0]);
        let bend=almost_straight.add_node([0.0,0.0]);
        let angle=0.001f32.to_radians();
        let east=almost_straight.add_node([30.0*angle.cos(),30.0*angle.sin()]);
        almost_straight.add_segment(west,bend,0).unwrap();
        almost_straight.add_segment(bend,east,0).unwrap();
        assert!(almost_straight.junction_outline(bend).is_none(),
            "sub-threshold directional noise should not create a patch");
    }

    #[test]
    fn near_straight_join_does_not_trigger_long_sidewalk_runout(){
        let mut roads=Roads::default();
        let west=roads.add_node([-30.0,0.0]);
        let bend=roads.add_node([0.0,0.0]);
        let angle=2.0f32.to_radians();
        let east=roads.add_node([30.0*angle.cos(),30.0*angle.sin()]);
        let segment=roads.add_segment(west,bend,0).unwrap();
        roads.add_segment(bend,east,0).unwrap();
        let road_trim=roads.junction_trim_distance(bend,segment).unwrap();
        let sidewalk_trim=roads.junction_sidewalk_trim_distance(bend,segment,0).unwrap();
        assert!((road_trim-sidewalk_trim).abs()<1e-5,
            "shallow continuous bends should not consume long sidewalk run-outs");
    }

    #[test]
    fn shallow_two_arm_bend_is_distinguished_from_full_intersections(){
        let mut roads=Roads::default();
        let west=roads.add_node([-30.0,0.0]);
        let bend=roads.add_node([0.0,0.0]);
        let angle=2.0f32.to_radians();
        let east=roads.add_node([30.0*angle.cos(),30.0*angle.sin()]);
        roads.add_segment(west,bend,0).unwrap();
        roads.add_segment(bend,east,0).unwrap();
        assert!(roads.is_shallow_two_arm_bend(bend));
        let branch=roads.add_node([0.0,30.0]);
        roads.add_segment(bend,branch,0).unwrap();
        assert!(!roads.is_shallow_two_arm_bend(bend));
    }

    #[test]
    fn junction_curb_foot_matches_each_approach_cross_section_endpoint() {
        let mut roads=Roads::default();
        let center=roads.add_node([0.0,0.0]);
        let east=roads.add_node([40.0,0.0]);
        let north=roads.add_node([0.0,40.0]);
        let west=roads.add_node([-40.0,0.0]);
        roads.add_curved_segment(center,east,0,[15.0,25.0],[30.0,15.0]).unwrap();
        roads.add_segment(center,north,0).unwrap();
        roads.add_segment(center,west,0).unwrap();
        let terrain=Terrain::default_world();
        let (arms,_)=roads.solve_junction(center,Some(&terrain)).unwrap();
        let corners=roads.junction_corners(center,&terrain).unwrap();
        assert_eq!(corners.len(),arms.len());
        for (index,corner) in corners.iter().enumerate() {
            let a=&arms[index];
            let b=&arms[(index+1)%arms.len()];
            let start=corner.curb_inner.first().unwrap();
            let end=corner.curb_inner.last().unwrap();
            let expected_from_frame=|arm:&Arm,offset:f32|{
                let segment=roads.get_segment(arm.seg).unwrap();
                let distance=if segment.a==center{arm.trim}else{segment.length-arm.trim};
                let (center_pos,_tangent,left,miter_scale)=roads.cross_section_frame(arm.seg,distance);
                let arm_left=if segment.a==center{left}else{mul(left,-1.0)};
                add(center_pos,mul(arm_left,offset*miter_scale))
            };
            let expected_start=expected_from_frame(a,a.curb_plus);
            let expected_end=expected_from_frame(b,-b.curb_minus);
            assert!((start[0]-expected_start[0]).abs()<1e-4);
            assert!((start[2]-expected_start[1]).abs()<1e-4);
            assert!((end[0]-expected_end[0]).abs()<1e-4);
            assert!((end[2]-expected_end[1]).abs()<1e-4);
        }
    }

    #[test]
    fn shallow_sidewalk_return_stays_near_straight_and_finite(){
        let angle=10.0f32.to_radians();
        let a=test_arm([0.0,0.0],[1.0,0.0]);
        let b=test_arm([0.0,30.0],[angle.cos(),angle.sin()]);
        let curve=sidewalk_curve(&a,3.0,&b,3.0);
        assert_eq!(curve.len(),CORNER_STEPS+1);
        assert!(curve.iter().flatten().all(|v|v.is_finite()));
        let chord={
            let first=curve[0];let last=curve[curve.len()-1];
            ((last[0]-first[0]).powi(2)+(last[2]-first[2]).powi(2)).sqrt()
        };
        let length:f32=curve.windows(2).map(|pair|{
            ((pair[1][0]-pair[0][0]).powi(2)+(pair[1][2]-pair[0][2]).powi(2)).sqrt()
        }).sum();
        assert!(chord>1.0);
        assert!(length/chord<1.10,"shallow return should remain close to a straight connector");
    }

    #[test]
    fn elongated_skew_x_returns_remain_finite_and_bounded(){
        // A skew X has four arms but its adjacent corner angles are not all
        // right angles. Exercise the long-sidewalk return independently of
        // the solver's compact-corner assumptions.
        let angles=[0.0f32,165.0,90.0,345.0];
        let arms:Vec<Arm>=angles.iter().map(|degrees|{
            let radians=degrees.to_radians();
            test_arm([0.0,0.0],[radians.cos(),radians.sin()])
        }).collect();
        for i in 0..arms.len(){
            let curve=sidewalk_curve(&arms[i],3.0,&arms[(i+1)%arms.len()],3.0);
            assert!(curve.iter().flatten().all(|value|value.is_finite()));
            assert_eq!(curve.len(),CORNER_STEPS+1);
        }
    }

    #[test]
    fn shallow_angle_trim_uses_full_width_runout_but_respects_segment_cap(){
        let requested=shallow_sidewalk_extra(3.5,3.0,10.0);
        let expected=3.5/(10.0f32.to_radians()*0.5).tan();
        assert!((requested-expected).abs()<1e-4);
        assert!(requested>30.0);
        assert!(MAX_TRIM_SHARE>0.5 && MAX_TRIM_SHARE<0.6);
        assert!(shallow_sidewalk_extra(3.5,3.0,25.0)<requested);
    }


    #[test]
    fn shifted_sidewalk_arm_reuses_the_exact_curved_cross_section_frame() {
        let mut roads=Roads::default();
        let center=roads.add_node([0.0,0.0]);
        let east=roads.add_node([40.0,0.0]);
        let north=roads.add_node([0.0,40.0]);
        roads.add_curved_segment(center,east,0,[15.0,25.0],[30.0,15.0]).unwrap();
        roads.add_segment(center,north,0).unwrap();
        let terrain=Terrain::default_world();
        let (arms,_)=roads.solve_junction(center,Some(&terrain)).unwrap();
        let arm=&arms[0];
        let shifted=shifted_arm_with_frame(&roads,&terrain,center,arm,5.0);
        let segment=roads.get_segment(arm.seg).unwrap();
        let at_a=segment.a==center;
        let current_distance=if at_a{arm.trim}else{segment.length-arm.trim};
        let distance=(if at_a{current_distance+5.0}else{current_distance-5.0}).clamp(0.0,segment.length);
        let (expected_pos,tangent,left,scale)=roads.cross_section_frame(arm.seg,distance);
        let expected_dir=if at_a{tangent}else{mul(tangent,-1.0)};
        let expected_left=if at_a{left}else{mul(left,-1.0)};
        assert!((shifted.mouth[0]-expected_pos[0]).abs()<1e-5);
        assert!((shifted.mouth[1]-expected_pos[1]).abs()<1e-5);
        assert!((shifted.mouth_dir[0]-expected_dir[0]).abs()<1e-5);
        assert!((shifted.mouth_dir[1]-expected_dir[1]).abs()<1e-5);
        assert!((shifted.mouth_left[0]-expected_left[0]).abs()<1e-5);
        assert!((shifted.mouth_left[1]-expected_left[1]).abs()<1e-5);
        assert!((shifted.mouth_miter_scale-scale).abs()<1e-5);
        assert!((shifted.height-roads.height_at_distance(arm.seg,distance,&terrain)).abs()<1e-5);
    }

    #[test]
    fn sidewalk_trim_shift_does_not_move_road_arm(){
        let arm=test_arm([4.0,5.0],[1.0,0.0]);
        let shifted=shifted_arm(&arm,12.0);
        assert_eq!(arm.mouth,[4.0,5.0]);
        assert_eq!(shifted.mouth,[16.0,5.0]);
    }

    #[test]
    fn intersection_and_hard_bend_curb_width_stays_uniform_at_apex(){
        let terrain=Terrain::default_world();
        let assert_uniform=|roads:&Roads,node:u32,label:&str|{
            let expected=roads.get_profile(0).unwrap().curb_width;
            let corners=roads.junction_corners(node,&terrain).unwrap();
            assert!(!corners.is_empty());
            for (ci,corner) in corners.iter().enumerate(){
                let mut min_w=f32::INFINITY;
                let mut max_w=0.0f32;
                for i in 0..corner.curb_inner.len(){
                    let a=corner.curb_inner[i];
                    let b=corner.walk_inner[i];
                    let w=((b[0]-a[0]).powi(2)+(b[2]-a[2]).powi(2)).sqrt();
                    min_w=min_w.min(w);
                    max_w=max_w.max(w);
                }
                assert!(min_w>=expected*0.85 && max_w<=expected*1.15,
                    "{label} corner {ci}: curb width drifted at apex: min={min_w:.4} max={max_w:.4} expected={expected:.4}");
            }

        };

        let mut cross=Roads::default();
        let c=cross.add_node([0.0,0.0]);
        for target in [[40.0,0.0],[0.0,40.0],[-40.0,0.0],[0.0,-40.0]]{
            let n=cross.add_node(target);
            cross.add_segment(c,n,0).unwrap();
        }
        assert_uniform(&cross,c,"4-arm 90deg");

        let mut bend=Roads::default();
        let west=bend.add_node([-40.0,0.0]);
        let pivot=bend.add_node([0.0,0.0]);
        let north=bend.add_node([0.0,40.0]);
        bend.add_segment(west,pivot,0).unwrap();
        bend.add_segment(pivot,north,0).unwrap();
        assert_uniform(&bend,pivot,"90deg hard bend");

        let mut fork=Roads::default();
        let hub=fork.add_node([0.0,0.0]);
        let main_w=fork.add_node([-50.0,0.0]);
        let main_e=fork.add_node([50.0,0.0]);
        let angle=20.0f32.to_radians();
        let branch=fork.add_node([50.0*angle.cos(),50.0*angle.sin()]);
        fork.add_segment(main_w,hub,0).unwrap();
        let seg_e=fork.add_segment(hub,main_e,0).unwrap();
        fork.add_segment(hub,branch,0).unwrap();
        assert_uniform(&fork,hub,"20deg shallow fork");
        let corners=fork.junction_corners(hub,&terrain).unwrap();
        let seg_e_trim=fork.junction_sidewalk_trim_distance(hub,seg_e,0).unwrap();
        assert!(corners.iter().any(|corner|(corner.curb_start_v-seg_e_trim).abs()<1e-3 || (corner.curb_end_v-seg_e_trim).abs()<1e-3),
            "shallow fork curb_start_v/curb_end_v must align with sidewalk trim distance");
    }

    #[test]
    fn mixed_curb_profiles_keep_junction_corners_and_surface_regions() {
        let mut roads = Roads::default();
        let mut alternate = roads.get_profile(0).unwrap().clone();
        alternate.name = "Raised concrete curb".into();
        alternate.surface = "concrete".into();
        alternate.curb_height = 0.3;
        alternate.curb_width = 0.24;
        let alternate_id = roads.add_profile(alternate).unwrap();

        let center = roads.add_node([0.0, 0.0]);
        let targets = [[40.0, 0.0], [0.0, 40.0], [-40.0, 0.0], [0.0, -40.0]];
        for (index, target) in targets.into_iter().enumerate() {
            let node = roads.add_node(target);
            roads.add_segment(center, node, if index % 2 == 0 { 0 } else { alternate_id }).unwrap();
        }

        let terrain = Terrain::default_world();
        let corners = roads.junction_corners(center, &terrain).unwrap();
        assert_eq!(corners.len(), 4);
        assert!(corners.iter().any(|corner| {
            (corner.curb_height - 0.15).abs() < 1e-4
                && (corner.curb_height_end - 0.3).abs() < 1e-4
        }));
        assert!(corners.iter().all(|corner| {
            corner.curb_inner.iter().flatten().all(|value| value.is_finite())
                && corner.walk_inner.iter().flatten().all(|value| value.is_finite())
        }));

        let triangles = roads.junction_triangles(center, &terrain).unwrap();
        assert!(triangles.iter().any(|triangle| triangle.surface == "asphalt"));
        assert!(triangles.iter().any(|triangle| triangle.surface == "concrete"));
    }
}

impl Roads{
 fn two_arm_bend_angle_degrees(&self,node_id:u32)->Option<f32>{
  let neighbors=self.neighbors(node_id);
  if neighbors.len()!=2{return None;}
  let mut directions=Vec::with_capacity(2);
  for (_,segment_id) in neighbors{
   let segment=self.get_segment(segment_id)?;
   let at_a=segment.a==node_id;
   let (_,tangent)=self.centerline_at(segment_id,if at_a{0.0}else{segment.length});
   directions.push(if at_a{tangent}else{mul(tangent,-1.0)});
  }
  Some(cross(directions[0],directions[1]).abs()
   .atan2(-dot(directions[0],directions[1])).to_degrees())
 }
 /// True when a two-arm connection needs a shared bend surface.
 pub fn is_two_arm_bend(&self,node_id:u32)->bool{
  self.two_arm_bend_angle_degrees(node_id).is_some_and(|angle|angle>=BEND_MIN_DEGREES)
 }
 /// True for a shallow two-arm bend handled as a continuous road rather than
 /// a branch intersection.
 pub fn is_shallow_two_arm_bend(&self,node_id:u32)->bool{
  self.two_arm_bend_angle_degrees(node_id).is_some_and(|angle|angle>=BEND_MIN_DEGREES&&angle<5.0)
 }

 fn solve_junction(&self,node_id:u32,terrain:Option<&Terrain>)->Option<(Vec<Arm>,f32)>{
  let node=self.get_node(node_id)?.pos; let neighbors=self.neighbors(node_id);
  if neighbors.len()<2{return None;}
  let mut arms=Vec::with_capacity(neighbors.len()); let mut node_heights=Vec::new();
  for (_,sid) in neighbors{
   let seg=self.get_segment(sid)?; let profile=self.get_profile(seg.profile_id)?;
   if seg.length<=1e-3{return None;}
   let at_a=seg.a==node_id;
   let (_,t)=self.centerline_at(sid,if at_a{0.0}else{seg.length});
   let dir=if at_a{t}else{mul(t,-1.0)};
   let side=|s:u8|{
    let cs=profile.cross_section_on(s);
    let w=if s==0{profile.left_carriageway_width()}else{profile.right_carriageway_width()};
    (w,cs.curb_inner.abs(),(cs.sidewalk_inner.abs(),cs.sidewalk_outer.abs()))
   };
   let (plus,minus)=if at_a{(side(0),side(1))}else{(side(1),side(0))};
   arms.push(Arm{seg:sid,dir,plus:plus.0,minus:minus.0,curb_plus:plus.1,curb_minus:minus.1,walk_plus:plus.2,walk_minus:minus.2,
    trim:0.0,walk_plus_trim:0.0,walk_minus_trim:0.0,mouth:node,mouth_dir:dir,mouth_left:normal(dir),mouth_miter_scale:1.0,height:0.0});
   if let Some(tr)=terrain{node_heights.push(self.height_at_distance(sid,if at_a{0.0}else{seg.length},tr));}
  }
  arms.sort_by(|a,b|a.dir[1].atan2(a.dir[0]).total_cmp(&b.dir[1].atan2(b.dir[0])));
  if arms.len()==2{
   let angle=cross(arms[0].dir,arms[1].dir).abs()
    .atan2(-dot(arms[0].dir,arms[1].dir)).to_degrees();
   if angle<BEND_MIN_DEGREES{return None;}
  }
  let mut reaches=vec![0.0f32;arms.len()];
  for i in 0..arms.len(){
   let j=(i+1)%arms.len(); let a=&arms[i]; let b=&arms[j];
   if let Some((t,s))=meet(mul(normal(a.dir),a.plus),a.dir,mul(normal(b.dir),-b.minus),b.dir){
    if t.is_finite()&&s.is_finite(){reaches[i]=reaches[i].max(t.max(0.0));reaches[j]=reaches[j].max(s.max(0.0));}
   }
  }
  for (i,a) in arms.iter_mut().enumerate(){
   let seg=self.get_segment(a.seg)?; let at_a=seg.a==node_id;
   a.trim=(reaches[i]+CORNER_RADIUS).min(seg.length*MAX_TRIM_SHARE);
   let d=if at_a{a.trim}else{seg.length-a.trim};
   let (p,t,left,miter_scale)=self.cross_section_frame(a.seg,d);
   a.mouth=p;
   a.mouth_dir=if at_a{t}else{mul(t,-1.0)};
   a.mouth_left=if at_a{left}else{mul(left,-1.0)};
   a.mouth_miter_scale=miter_scale;
   if let Some(tr)=terrain{a.height=self.height_at_distance(a.seg,d,tr);if !a.height.is_finite(){return None;}}
  }
  // Each sidewalk side is independent of the carriageway and opposite side.
  for a in arms.iter_mut(){a.walk_plus_trim=a.trim;a.walk_minus_trim=a.trim;}
  for i in 0..arms.len(){
   let j=(i+1)%arms.len();
   let angle=dot(arms[i].dir,arms[j].dir).clamp(-1.0,1.0).acos().to_degrees();
   let width_a=(arms[i].walk_plus.1-arms[i].walk_plus.0).abs();
   let width_b=(arms[j].walk_minus.1-arms[j].walk_minus.0).abs();
   if angle>=5.0 && angle<30.0 && width_a>1e-3 && width_b>1e-3{
    // A shallow approach needs a full-width tangent-based run-out to open the inside corner.
    // Cap each side independently so short approaches cannot be consumed.
    let requested_extra=shallow_sidewalk_extra(width_a,width_b,angle);
    let len_a=self.get_segment(arms[i].seg)?.length;
    let len_b=self.get_segment(arms[j].seg)?.length;
    // Preserve room for the opposite endpoint on short links: each junction
    // can consume at most MAX_TRIM_SHARE of a segment's length.
    let extra_a=requested_extra.min((len_a*MAX_TRIM_SHARE-arms[i].trim).max(0.0));
    let extra_b=requested_extra.min((len_b*MAX_TRIM_SHARE-arms[j].trim).max(0.0));
    arms[i].walk_plus_trim=arms[i].trim+extra_a;
    arms[j].walk_minus_trim=arms[j].trim+extra_b;
   }
  }
  let mut center=0.0;
  if !node_heights.is_empty(){
   let lo=node_heights.iter().copied().fold(f32::INFINITY,f32::min);
   let hi=node_heights.iter().copied().fold(f32::NEG_INFINITY,f32::max);
   if !lo.is_finite()||!hi.is_finite()||hi-lo>0.05{return None;}
   center=node_heights.iter().sum::<f32>()/node_heights.len() as f32;
  }
  Some((arms,center))
 }
 fn boundary(&self,arms:&[Arm])->Vec<([f32;3],usize)>{
  let mut p=Vec::new();
  for (i,a) in arms.iter().enumerate(){
   p.push(([a.point(-a.minus)[0],a.height,a.point(-a.minus)[1]],i));
   let b=&arms[(i+1)%arms.len()];
   for q in corner_curve(a,a.plus,b,b.minus).into_iter().take(CORNER_STEPS){
    p.push((q,i));
   }
  }
  // Convex hull is a conservative fallback for crowded/acute configurations.
  let hull=convex_hull(p.clone());
  if hull.len()>=3 {hull}else{p}
 }
 pub fn junction_outline(&self,node_id:u32)->Option<(Vec<[f32;2]>,u32)>{
  let (arms,_)=self.solve_junction(node_id,None)?;
  let dominant=arms.iter().filter_map(|a|self.get_segment(a.seg).and_then(|s|self.get_profile(s.profile_id)))
   .max_by(|a,b|a.width.total_cmp(&b.width))?.id;
  let boundary=self.boundary(&arms);
  Some((boundary.into_iter().map(|(p,_)|[p[0],p[2]]).collect(),dominant))
 }
 pub fn junction_trim_distance(&self,node_id:u32,seg_id:u32)->Option<f32>{
  self.solve_junction(node_id,None)?.0.iter().find(|a|a.seg==seg_id).map(|a|a.trim)
 }
   /// Side-specific sidewalk trim; side matches RoadProfile cross-section side 0/1.
  pub fn junction_sidewalk_trim_distance(&self,node_id:u32,seg_id:u32,side:u8)->Option<f32>{
   if side>1{return None;}
   let arms=self.solve_junction(node_id,None)?.0;
   let arm=arms.iter().find(|a|a.seg==seg_id)?;
   let at_a=self.get_segment(seg_id)?.a==node_id;
   let is_plus=if at_a{side==0}else{side==1};
   Some(if is_plus{arm.walk_plus_trim}else{arm.walk_minus_trim})
  }
pub fn junction_triangles(&self,node_id:u32,terrain:&Terrain)->Option<Vec<JunctionTriangle>>{
  let (arms,center_h)=self.solve_junction(node_id,Some(terrain))?;
  let boundary=self.boundary(&arms); if boundary.len()<3{return None;}
  // Use the boundary centroid, not the graph node, so the fan center is inside
  // the convex perimeter even for asymmetric cross-sections.
  let n=boundary.len() as f32;
  let center=[boundary.iter().map(|p|p.0[0]).sum::<f32>()/n,center_h,
   boundary.iter().map(|p|p.0[2]).sum::<f32>()/n];
  if !center.iter().all(|v|v.is_finite()){return None;}
  let mut out=Vec::new();
  for i in 0..boundary.len(){
   let (a,arm)=boundary[i];let b=boundary[(i+1)%boundary.len()].0;
   if [a[0],a[1],a[2],b[0],b[1],b[2]].iter().any(|v|!v.is_finite()){return None;}
   let area=cross(sub([b[0],b[2]],[a[0],a[2]]),sub([center[0],center[2]],[a[0],a[2]]));
   if !area.is_finite(){return None;} if area.abs()<=1e-4{continue;}
   let arm_a=arm;let arm_b=boundary[(i+1)%boundary.len()].1;
   let surface_a=self.get_profile(self.get_segment(arms[arm_a].seg)?.profile_id)?.surface.clone();
   let surface_b=self.get_profile(self.get_segment(arms[arm_b].seg)?.profile_id)?.surface.clone();
   // Split material transitions at a shared midpoint so both approaches own a
   // non-zero region and share the exact same dividing edge.
   if arm_a!=arm_b && surface_a!=surface_b{
    let mid=[(a[0]+b[0])*0.5,(a[1]+b[1])*0.5,(a[2]+b[2])*0.5];
    out.push(JunctionTriangle{positions:[center,b,mid],surface:surface_b});
    out.push(JunctionTriangle{positions:[center,mid,a],surface:surface_a});
   }else{
    out.push(JunctionTriangle{positions:[center,b,a],surface:surface_a});
   }
  }
  if out.is_empty(){None}else{Some(out)}
 }
 pub fn junction_corners(&self,node_id:u32,terrain:&Terrain)->Option<Vec<JunctionCorner>>{
  let (arms,_)=self.solve_junction(node_id,Some(terrain))?;let mut out=Vec::new();
  for i in 0..arms.len(){
   let a=&arms[i];let b=&arms[(i+1)%arms.len()];
   let pa=self.get_segment(a.seg).and_then(|s|self.get_profile(s.profile_id))?;
   let pb=self.get_segment(b.seg).and_then(|s|self.get_profile(s.profile_id))?;
   if a.walk_plus.1-a.walk_plus.0<=1e-3||b.walk_minus.1-b.walk_minus.0<=1e-3{continue;}
   let a_shifted=a.walk_plus_trim>a.trim+1e-4;
   let b_shifted=b.walk_minus_trim>b.trim+1e-4;
   let a_walk=shifted_arm_with_frame(self,terrain,node_id,a,(a.walk_plus_trim-a.trim).max(0.0));
   let b_walk=shifted_arm_with_frame(self,terrain,node_id,b,(b.walk_minus_trim-b.trim).max(0.0));
   let segment_a=self.get_segment(a.seg)?;
   let segment_b=self.get_segment(b.seg)?;
   let a_at_a=segment_a.a==node_id;
   let b_at_a=segment_b.a==node_id;
   let a_sign=if a_at_a{1.0}else{-1.0};
   let b_sign=if b_at_a{-1.0}else{1.0};
   let curb_w_a=(a.walk_plus.0-a.curb_plus).max(0.0);
   let curb_w_b=(b.walk_minus.0-b.curb_minus).max(0.0);
   let (curb_inner,walk_inner,walk_outer,curb_start_v,curb_end_v)=if a_shifted||b_shifted{
    // Shallow-angle corners pull the sidewalk back past the carriageway trim.
    // Offset the curb foot roadward from walk_inner so the curb stays constant-width
    // instead of stretching diagonally between mismatched curves.
    let wi=sidewalk_curve(&a_walk,a.walk_plus.0,&b_walk,b.walk_minus.0);
    let ci=offset_corner_curve(&wi,-curb_w_a,-curb_w_b,a_walk.mouth_left,mul(b_walk.mouth_left,-1.0))
     .unwrap_or_else(||sidewalk_curve(&a_walk,a.curb_plus,&b_walk,b.curb_minus));
    let wo=sidewalk_curve(&a_walk,a.walk_plus.1,&b_walk,b.walk_minus.1);
    let csv=if a_at_a{a.walk_plus_trim}else{segment_a.length-a.walk_plus_trim};
    let cev=if b_at_a{b.walk_minus_trim}else{segment_b.length-b.walk_minus_trim};
    (ci,wi,wo,csv,cev)
   }else{
    // Regular intersections and bends share exact arm mouths. Offset walk_inner
    // from curb_inner so the curb stays uniform around the apex; fall back to
    // the matching corner_curve only on extreme hairpins where an offset folds.
    let ci=corner_curve(a,a.curb_plus,b,b.curb_minus);
    let wi=offset_corner_curve(&ci,curb_w_a,curb_w_b,a.mouth_left,mul(b.mouth_left,-1.0))
     .unwrap_or_else(||corner_curve(a,a.walk_plus.0,b,b.walk_minus.0));
    let wo=corner_curve(a,a.walk_plus.1,b,b.walk_minus.1);
    let csv=if a_at_a{a.trim}else{segment_a.length-a.trim};
    let cev=if b_at_a{b.trim}else{segment_b.length-b.trim};
    (ci,wi,wo,csv,cev)
   };
   out.push(JunctionCorner{
    node_id,
    road_start_segment:a.seg,
    road_end_segment:b.seg,
    road:corner_curve(a,a.plus,b,b.minus),
    curb_inner,
    walk_inner,
    walk_outer,
    curb_height:pa.curb_height,curb_height_end:pb.curb_height,
    curb_start_v,
    curb_end_v,
    curb_start_inner_u:a_sign*a.curb_plus,curb_start_outer_u:a_sign*a.walk_plus.0,
    curb_end_inner_u:b_sign*b.curb_minus,curb_end_outer_u:b_sign*b.walk_minus.0,
    walk_start_v:if a_at_a{a.walk_plus_trim}else{segment_a.length-a.walk_plus_trim},
    walk_end_v:if b_at_a{b.walk_minus_trim}else{segment_b.length-b.walk_minus_trim},
    walk_start_inner_u:a_sign*a.walk_plus.0,walk_start_outer_u:a_sign*a.walk_plus.1,
    walk_end_inner_u:b_sign*b.walk_minus.0,walk_end_outer_u:b_sign*b.walk_minus.1,
   });
  }
  Some(out)
 }
 pub fn lane_connections(&self,node_id:u32,terrain:&Terrain)->Vec<LaneConnection>{
  let Some((arms,_))=self.solve_junction(node_id,Some(terrain))else{return Vec::new()};
  let lanes=|a:&Arm,incoming:bool|->Vec<(u8,[f32;3])>{
   let Some(seg)=self.get_segment(a.seg)else{return Vec::new()};let Some(p)=self.get_profile(seg.profile_id)else{return Vec::new()};
   let at_a=seg.a==node_id;
   // Right-hand traffic: A->B uses geometric right lanes, B->A uses left.
   let travel_a_to_b=if incoming{at_a}else{!at_a};
   let side=if travel_a_to_b{1}else{0};let count=p.lane_count_on(side);
   (0..count).map(|i|{
    let lane=if side==0{i}else{p.lane_count_on(0)+i};
    let d=if at_a{a.trim}else{seg.length-a.trim};let q=self.lane_point(a.seg,lane,d);
    (lane,[q[0],a.height,q[1]])
   }).collect()
  };
  let mut out=Vec::new();
  for from in &arms{
   let ins=lanes(from,true);if ins.is_empty(){continue;}
   let heading=mul(from.mouth_dir,-1.0);
   for to in &arms{
    if from.seg==to.seg{continue;}let outs=lanes(to,false);if outs.is_empty(){continue;}
    let side=dot(to.dir,normal(heading));
    let turn=if dot(to.dir,heading)>0.5&&side.abs()<0.5{Turn::Through}else if side<0.0{Turn::Right}else{Turn::Left};
    for (rank,&(from_lane,p0)) in ins.iter().enumerate(){
     // One connector per incoming lane/exit in this data-only foundation.
     let index=match turn{Turn::Left=>0,Turn::Right=>outs.len()-1,Turn::Through=>rank.min(outs.len()-1)};
     let (to_lane,p3)=outs[index];let a=[p0[0],p0[2]];let d=[p3[0],p3[2]];
     let h=(dot(sub(d,a),sub(d,a)).sqrt()*0.4).max(1.0);
     let c1=add(a,mul(heading,h));let c2=sub(d,mul(to.mouth_dir,h));
     let points=(0..=LANE_STEPS).map(|k|{
      let u=k as f32/LANE_STEPS as f32;let v=1.0-u;
      let p=add(add(mul(a,v*v*v),mul(c1,3.0*v*v*u)),add(mul(c2,3.0*v*u*u),mul(d,u*u*u)));
      [p[0],p0[1]*v+p3[1]*u,p[1]]
     }).collect();
     out.push(LaneConnection{from_segment:from.seg,from_lane,to_segment:to.seg,to_lane,turn,points});
    }
   }
  }
  out
 }
}
