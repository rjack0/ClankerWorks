//! Serde-compatible JSON wire adapter for SolidCore planar profiles, using the fast JSON value.
use crate::json::Value;
use cad_values::{Loop2, Region2, Seg2, Vec2, MAX_BEZIER_CTRL};
use std::collections::BTreeMap;

fn obj(pairs: impl IntoIterator<Item=(&'static str,Value)>) -> Value { Value::Object(pairs.into_iter().map(|(k,v)|(k.to_owned(),v)).collect::<BTreeMap<_,_>>()) }
fn v2(v: Vec2)->Value { Value::Array(vec![Value::F64(v.x), Value::F64(v.y)]) }
fn number(v:&Value)->Result<f64,String>{v.as_f64().filter(|n|n.is_finite()).ok_or_else(||"expected finite number".into())}
fn get<'a>(v:&'a Value,k:&str)->Result<&'a Value,String>{v.get(k).ok_or_else(||format!("missing {k}"))}
fn get_v2(v:&Value)->Result<Vec2,String>{let a=v.as_array().ok_or("expected vector array")?;if a.len()!=2{return Err("expected two vector coordinates".into())};Ok(Vec2::new(number(&a[0])?,number(&a[1])?))}
/// Convert one original SolidCore curve to its established tagged JSON form.
pub fn segment_to_json(s:&Seg2)->Value { match *s {
 Seg2::Line{a,b}=>obj([("type",Value::String("line".into())),("a",v2(a)),("b",v2(b))]),
 Seg2::Arc{center,radius,start,sweep}=>obj([("type",Value::String("arc".into())),("center",v2(center)),("radius",Value::F64(radius)),("start",Value::F64(start)),("sweep",Value::F64(sweep))]),
 Seg2::Cubic{p0,p1,p2,p3}=>obj([("type",Value::String("cubic".into())),("p0",v2(p0)),("p1",v2(p1)),("p2",v2(p2)),("p3",v2(p3))]),
 Seg2::Conic{a,apex,b,w}=>obj([("type",Value::String("conic".into())),("a",v2(a)),("apex",v2(apex)),("b",v2(b)),("w",Value::F64(w))]),
 Seg2::Bezier{n,p}=>obj([("type",Value::String("bezier".into())),("n",Value::U64(n as u64)),("p",Value::Array(p.into_iter().map(v2).collect()))]),
}}
/// Parse the established tagged JSON form; geometric validity remains a separate kernel check.
pub fn segment_from_json(v:&Value)->Result<Seg2,String> { let typ=get(v,"type")?.as_str().ok_or("type must be a string")?;let point=|name| get_v2(get(v,name)?);let num=|name| number(get(v,name)?);Ok(match typ {
 "line"=>Seg2::Line{a:point("a")?,b:point("b")?},
 "arc"=>Seg2::Arc{center:point("center")?,radius:num("radius")?,start:num("start")?,sweep:num("sweep")?},
 "cubic"=>Seg2::Cubic{p0:point("p0")?,p1:point("p1")?,p2:point("p2")?,p3:point("p3")?},
 "conic"=>Seg2::Conic{a:point("a")?,apex:point("apex")?,b:point("b")?,w:num("w")?},
 "bezier"=>{let n=match get(v,"n")? {Value::U64(n)=>u8::try_from(*n).map_err(|_|"degree is outside u8")?,Value::I64(n)=>u8::try_from(*n).map_err(|_|"degree is outside u8")?,_=>return Err("degree must be an integer".into())};let a=get(v,"p")?.as_array().ok_or("controls must be an array")?;if a.len()!=MAX_BEZIER_CTRL{return Err("incorrect number of controls".into())};let mut p=[Vec2::ZERO;MAX_BEZIER_CTRL];for (out,source) in p.iter_mut().zip(a){*out=get_v2(source)?}Seg2::Bezier{n,p}},
 _=>return Err(format!("unknown curve type {typ}")), }) }
/// Serialize the original region wire structure.
pub fn region_to_json(r:&Region2)->Value { fn lp(l:&Loop2)->Value{obj([("segs",Value::Array(l.segs.iter().map(segment_to_json).collect()))])}obj([("outer",lp(&r.outer)),("holes",Value::Array(r.holes.iter().map(lp).collect()))]) }
/// Parse a region without asserting loop closure or manifold validity.
pub fn region_from_json(v:&Value)->Result<Region2,String> { fn lp(v:&Value)->Result<Loop2,String>{let rows=get(v,"segs")?.as_array().ok_or("segments must be an array")?;Ok(Loop2{segs:rows.iter().map(segment_from_json).collect::<Result<_,_>>()?})}let outer=lp(get(v,"outer")?)?;let holes=get(v,"holes")?.as_array().ok_or("holes must be an array")?.iter().map(lp).collect::<Result<_,_>>()?;Ok(Region2{outer,holes}) }
