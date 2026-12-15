mod legacy;
use solidcraft_machines_core::state;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Instant;
/// Commands implemented entirely by the extracted fast core. Unknown native-engine
/// commands fail; this is not a replacement for SolidCraft Session or its geometry kernel.
fn execute_fast_command(id:&str, p:&Value) -> Result<Value,String> {
    match id {
        "solidcore.planar.rectangle_three_point" => {
            let point=|name:&str| -> Result<[f64;2],String> {let a=p.get(name).and_then(Value::as_array).ok_or_else(||format!("{name} must be [x,y]"))?;if a.len()!=2{return Err(format!("{name} must be [x,y]"));}let n=|v:&Value|v.as_f64().filter(|x|x.is_finite()).ok_or_else(||format!("{name} must contain finite numbers"));Ok([n(&a[0])?,n(&a[1])?])};
            let corners=solidcraft_machines_core::planar_geometry::planar::rectangle_three_point(point("a")?,point("b")?,point("cursor")?,p.get("square").and_then(Value::as_bool).unwrap_or(false)).ok_or("degenerate or invalid rectangle")?;
            Ok(json!({"corners":corners,"units":"caller-supplied consistent length unit","implementation":"SolidCore cad-planar"}))
        },
        "solidcore.profile.measure" => {
            use solidcraft_machines_core::profile_geometry::profile::{Loop2Geom,Region2Geom};use solidcraft_machines_core::geometry_values::Region2;
            let region:Region2=serde_json::from_value(p.clone()).map_err(|e|e.to_string())?;let count:usize=region.loops().map(|l|l.segs.len()).sum();
            if count==0||count>10_000||region.loops().any(|l|l.segs.is_empty()||!l.is_closed(1e-8)){return Err("profile has empty, unclosed, or too many segments".into());}
            let area=region.area();if !area.is_finite()||area<=0.0{return Err("profile has invalid area".into());}
            Ok(json!({"area":area,"segment_count":count,"hole_count":region.holes.len(),"scope":"SolidCore analytic area; closure checked; self-intersection and hole placement are not certified"}))
        },
        "engineering.shaft.screen" => {
            use solidcraft_machines_core::mechanics::engineering_shaft_strength::{screen,Input};
            let number=|key:&str|p.get(key).and_then(Value::as_f64).filter(|n|n.is_finite()).ok_or_else(||format!("{key} must be a finite number"));
            let input=Input{bending_moment_nm:number("bending_moment_nm")?,torque_nm:number("torque_nm")?,outer_diameter_m:number("outer_diameter_m")?,inner_diameter_m:number("inner_diameter_m")?,yield_strength_pa:number("yield_strength_pa")?,required_safety_factor:number("required_safety_factor")?};
            let out=screen(input).map_err(str::to_owned)?;
            Ok(json!({"bending_stress_pa":out.bending_stress_pa,"torsional_shear_pa":out.torsional_shear_pa,"von_mises_pa":out.von_mises_pa,"allowable_von_mises_pa":out.allowable_von_mises_pa,"passes":out.passes,"scope":"conditional uniform shaft static stress screen; no fatigue, concentration, bearing distribution or material verification"}))
        },
        _=>Err(format!("unsupported fast-core command {id}")),
    }
}

fn execute() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() { return legacy::run(); }
    let command = &args[0];
    if command == "run-commands" {
        if args.len()!=2{return Err("usage: run-commands FILE".into());}
        let raw=std::fs::read(&args[1]).map_err(|e|e.to_string())?;if raw.len()>8*1024*1024{return Err("command script exceeds 8 MiB".into());}
        let script:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
        let list=solidcraft_machines_core::command_script::script_steps(&script).map_err(str::to_owned)?;
        let run=solidcraft_machines_core::command_script::run_steps(list,|_,id,p|execute_fast_command(id,p),|_,_|{});
        let failure=run.failure.map(|f|json!({"step":f.index+1,"command":f.command,"error":f.error.unwrap_or_else(||"missing `command`".into())}));
        println!("{}",json!({"results":run.results,"error":failure,"scope":"fast core only; unimplemented SolidCraft Session commands return errors"}));
        if failure.is_some(){return Err("fast-core script stopped at a failed step".into());}return Ok(());
    }
    if command == "profile-measure" {
        use solidcraft_machines_core::profile_geometry::profile::{Loop2Geom,Region2Geom};
        use solidcraft_machines_core::geometry_values::Region2;
        if args.len()!=2{return Err("usage: profile-measure FILE".into());}
        let raw=std::fs::read(&args[1]).map_err(|e|e.to_string())?;if raw.len()>1024*1024{return Err("profile exceeds 1 MiB".into());}
        let region:Region2=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
        let count:usize=region.loops().map(|l|l.segs.len()).sum();
        if count==0||count>10_000||region.loops().any(|l|l.segs.is_empty()||!l.is_closed(1e-8)){return Err("profile has empty, unclosed, or too many segments".into());}
        let area=region.area();if !area.is_finite()||area<=0.0{return Err("profile has invalid area".into());}
        println!("{}",json!({"area":area,"segment_count":count,"hole_count":region.holes.len(),"scope":"SolidCore analytic area; closure checked; self-intersection and hole placement are not certified"}));return Ok(());
    }
    if let Some(id)=match command.as_str() {
        "screen-shaft"=>Some("engineering.shaft.screen"),
        "sketch-rectangle"=>Some("solidcore.planar.rectangle_three_point"),
        _=>None,
    } {
        if args.len()!=2{return Err(format!("usage: {command} FILE"));}
        let raw=std::fs::read(&args[1]).map_err(|e|e.to_string())?;
        if raw.len()>1024*1024{return Err(match command.as_str(){"profile-measure"=>"profile exceeds 1 MiB","sketch-rectangle"=>"sketch input exceeds 1 MiB",_=>"input exceeds 1 MiB"}.into());}
        let params:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
        println!("{}",execute_fast_command(id,&params)?);return Ok(());
    }
    if command == "bom-walk" {
        use solidcraft_machines_core::document_quantity::{ListingType, ListingView};
        use solidcraft_machines_core::document_quantity::walker::{self,ComponentFacts,Placement,WalkRequest};
        use std::collections::BTreeMap;
        if args.len()!=2{return Err("usage: bom-walk FILE".into());}
        let raw=std::fs::read(&args[1]).map_err(|e|e.to_string())?;if raw.len()>8*1024*1024{return Err("assembly exceeds 8 MiB".into());}
        let doc:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
        let rows=doc.get("components").and_then(Value::as_array).ok_or("components array required")?;
        if rows.len()>100_000{return Err("too many components".into());}
        let mut facts=BTreeMap::new();let mut children:BTreeMap<u64,Vec<Placement>>=BTreeMap::new();
        for row in rows {
            let id=row.get("id").and_then(Value::as_u64).ok_or("component id required")?;
            let placements=row.get("placements").and_then(Value::as_array).ok_or("placements array required")?;
            if facts.contains_key(&id){return Err("duplicate component id".into());}
            let flag=|key:&str|row.get(key).and_then(Value::as_bool).unwrap_or(false);
            facts.insert(id,ComponentFacts{contents:!placements.is_empty(),bodies:flag("bodies"),numbered:flag("numbered"),switched_off:flag("suppressed")});
            let mut out=Vec::with_capacity(placements.len());for p in placements {
                let kind=match p.get("kind").and_then(Value::as_str).unwrap_or("normal") {"normal"=>ListingType::Normal,"phantom"=>ListingType::Phantom,"purchased"=>ListingType::Purchased,"reference"=>ListingType::Reference,"inseparable"=>ListingType::Inseparable,_=>return Err("unknown BOM type".into())};
                out.push(Placement{occurrence:p.get("occurrence").and_then(Value::as_u64).ok_or("occurrence required")?,component:p.get("component").and_then(Value::as_u64).ok_or("component reference required")?,kind});
            }children.insert(id,out);
        }
        if children.values().flatten().any(|p|!facts.contains_key(&p.component)){return Err("placement refers to missing component".into());}
        let source=doc.get("source").and_then(Value::as_u64).ok_or("source required")?;if !facts.contains_key(&source){return Err("source component missing".into());}
        let view=match doc.get("view").and_then(Value::as_str).unwrap_or("flat") {"flat"=>ListingView::PartsOnly,"top"=>ListingView::FirstLevel,"all"=>ListingView::AllLevels,_=>return Err("unknown view".into())};
        let flag=|key:&str|doc.get(key).and_then(Value::as_bool).unwrap_or(false);
        let request=WalkRequest{source,view,fold:flag("fold"),purchased_contents:flag("purchased_contents"),suppressed_parts:flag("suppressed_parts"),members:true,max_depth:128,max_placements:100_000};
        let (entries,paths)=walker::walk(request,|id,out|if let Some(items)=children.get(&id){out.extend_from_slice(items)},|id|facts.get(&id).copied().unwrap_or_default()).map_err(|_|"assembly traversal limit exceeded")?;
        let result:Vec<Value>=entries.into_iter().zip(paths).map(|(e,path)|json!({"component":e.component,"type":format!("{:?}",e.kind),"holds":format!("{:?}",e.holds),"kit":e.kit,"path":path})).collect();
        println!("{}",json!({"entries":result,"scope":"SolidCraft assembly occurrence walk; grouping and resolved quantities separate"}));return Ok(());
    }
    if command == "bom-quantity" {
        use solidcraft_machines_core::document_quantity::{self as qty, Amount, Quantity, Uncounted};
        if args.len()!=2 {return Err("usage: bom-quantity FILE".into());}
        let raw=std::fs::read(&args[1]).map_err(|e|e.to_string())?;
        if raw.len()>1024*1024{return Err("quantity file exceeds 1 MiB".into());}
        let values:Value=serde_json::from_slice(&raw).map_err(|e|e.to_string())?;
        let rows=values.as_array().ok_or("expected an array of null, {pieces:n}, {length_mm:n}, or {invalid:true}")?;
        let mut amounts:Vec<Option<Option<Amount>>>=Vec::with_capacity(rows.len());
        for row in rows {if row.is_null(){amounts.push(None);continue;}
            if row.get("invalid").and_then(Value::as_bool)==Some(true){amounts.push(Some(None));continue;}
            let fields=row.as_object().ok_or("invalid quantity")?;if fields.len()!=1{return Err("quantity must have one field".into());}
            let (kind,entry)=fields.iter().next().ok_or("empty quantity")?;
            let value=entry.as_f64().filter(|v|v.is_finite()&&*v>0.0&&*v<=1e9).ok_or("quantity must be finite, positive, and at most 1e9")?;
            let amount=match kind.as_str(){"pieces"=>Amount::Pieces(value),"length_mm"=>Amount::Length(value),_=>return Err("unknown quantity unit".into())};amounts.push(Some(Some(amount)));
        }
        let result=match qty::add_up(amounts.iter().map(Option::as_ref)) {Quantity::Count=>json!({"kind":"count","placements":rows.len()}),Quantity::Pieces(v)=>json!({"kind":"pieces","value":v}),Quantity::Length(v)=>json!({"kind":"length_mm","value":v}),Quantity::Unknown(Uncounted::Mixed)=>json!({"kind":"unknown","reason":"mixed units"}),Quantity::Unknown(Uncounted::Invalid)=>json!({"kind":"unknown","reason":"invalid quantity"})};
        println!("{}",result);return Ok(());
    }
    if command == "prepare-native-plate" {
        if args.len()!=8 {return Err("usage: prepare-native-plate FILE WORKER_REV ROLE DOCUMENT NATIVE_REV FEATURE VOLUME_MM3".into());}
        let value=state::load(Path::new(&args[1]))?;
        let worker_rev=args[2].parse().map_err(|_|"invalid worker revision")?;
        let native_rev=args[5].parse().map_err(|_|"invalid native revision")?;
        let feature=args[6].parse().map_err(|_|"invalid feature ID")?;
        let volume=args[7].parse().map_err(|_|"invalid expected volume")?;
        let prepared=solidcraft_machines_core::native::prepare_plate(&value,worker_rev,&args[3],&args[4],native_rev,feature,volume)?;
        println!("{}",json!(prepared));return Ok(());
    }
    if command == "prepare-native-box" {
        if args.len()!=8 {return Err("usage: prepare-native-box FILE WORKER_REV ROLE DOCUMENT NATIVE_REV FEATURE VOLUME_MM3".into());}
        let value=state::load(Path::new(&args[1]))?;
        let worker_rev=args[2].parse().map_err(|_|"invalid worker revision")?;
        let native_rev=args[5].parse().map_err(|_|"invalid native revision")?;
        let feature=args[6].parse().map_err(|_|"invalid feature ID")?;
        let volume=args[7].parse().map_err(|_|"invalid expected volume")?;
        let prepared=solidcraft_machines_core::native::prepare_box(&value,worker_rev,&args[3],&args[4],native_rev,feature,volume)?;
        println!("{}",json!(prepared));return Ok(());
    }
    if command == "prepare-native" {
        if args.len()!=7 {return Err("usage: prepare-native FILE WORKER_REV DOCUMENT NATIVE_REV FEATURE VOLUME_MM3".into());}
        let value=state::load(Path::new(&args[1]))?;
        let worker_rev=args[2].parse().map_err(|_|"invalid worker revision")?;
        let native_rev=args[4].parse().map_err(|_|"invalid native revision")?;
        let feature=args[5].parse().map_err(|_|"invalid feature ID")?;
        let volume=args[6].parse().map_err(|_|"invalid expected volume")?;
        let prepared=solidcraft_machines_core::native::prepare_beam(&value,worker_rev,&args[3],native_rev,feature,volume)?;
        println!("{}",json!(prepared));return Ok(());
    }
    if !matches!(command.as_str(), "inspect" | "apply" | "run") { return Err("usage: inspect FILE | apply FILE REV CHANGES.json | run FILE REV".into()); }
    let file = args.get(1).ok_or("state file required")?;
    let path = Path::new(file);
    let start = Instant::now();
    let mut value = state::load(path)?;
    let result: Result<Value, String> = match command.as_str() {
        "inspect" if args.len() == 2 => Ok(value.clone()),
        "apply" if args.len() == 4 => {
            let expected = args[2].parse().map_err(|_| "invalid revision")?;
            let data = std::fs::read(&args[3]).map_err(|e| e.to_string())?;
            if data.len() > 1024 * 1024 {return Err("changes exceed 1 MiB".into());}
            let changes: Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            state::apply(&mut value, expected, &changes).and_then(|receipt| {state::save(path, &value)?;Ok(receipt)})
        }
        "run" if args.len() == 3 => {
            let expected = args[2].parse().map_err(|_| "invalid revision")?;
            state::evaluate(&mut value, expected).and_then(|receipt| {state::save(path, &value)?;Ok(receipt)})
        }
        _ => Err("wrong arguments".into()),
    };
    state::telemetry(&value,command,start.elapsed().as_secs_f64()*1000.0,if result.is_ok(){"ok"}else{"error"});
    match result {Ok(receipt)=>{println!("{}", json!(receipt));Ok(())},Err(error)=>Err(error)}
}
fn main(){if let Err(error)=execute(){eprintln!("{error}");std::process::exit(1);}}
