//! Drop-in pure Rust evaluator. Uses the worker's existing serde_json dependency.
//! Does not own persistence, CLI, or revision transactions. No geometry imports.
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

type R<T> = Result<T, String>;
fn arr(v: &Value) -> R<&Vec<Value>> { v.as_array().ok_or_else(||"expected array".into()) }
fn obj(v: &Value) -> R<&Map<String, Value>> { v.as_object().ok_or_else(||"expected object".into()) }
fn text(v: &Value) -> R<&str> { v.as_str().ok_or_else(||"expected string".into()) }
fn pop(s: &mut Vec<f64>) -> R<f64> { s.pop().ok_or_else(||"expression stack underflow".into()) }
fn eval(code: &Value, env: &BTreeMap<String,f64>) -> R<f64> {
    let mut s = Vec::with_capacity(16);
    for t in arr(code)? {
        if let Some(n) = t.as_f64() { s.push(n); continue; }
        let op = text(t)?;
        let v = match op {
            "pi" => std::f64::consts::PI,
            "neg" | "sqrt" | "ceil" | "abs" | "cos" => {
                let a=pop(&mut s)?;
                match op {"neg"=>-a,"sqrt"=>a.sqrt(),"ceil"=>a.ceil(),"abs"=>a.abs(),_=>a.cos()}
            },
            "+"|"-"|"*"|"/"|"^"|">"|">="|"<"|"<="|"==" => {
                let b=pop(&mut s)?; let a=pop(&mut s)?;
                match op {"+"=>a+b,"-"=>a-b,"*"=>a*b,"/"=>{if b==0.0{return Err("division by zero".into())} a/b},"^"=>a.powf(b),">"=>(a>b) as u8 as f64,">="=>(a>=b) as u8 as f64,"<"=>(a<b) as u8 as f64,"<="=>(a<=b) as u8 as f64,_=>(a==b) as u8 as f64}
            },
            name=>*env.get(name).ok_or_else(||format!("unbound {name}"))?,
        };
        if !v.is_finite(){return Err(format!("nonfinite result at {op}"))} s.push(v);
    }
    if s.len()!=1{return Err("expression stack not singular".into())} pop(&mut s)
}
#[derive(Debug, Clone)]
struct Role { id:String, module:String, family:String, quantity:Value }
fn roles(lib:&Value, mid:&str, m:&Value)->R<Vec<Role>> {
    let mut out=Vec::new(); let mut counts=BTreeMap::<String,u32>::new();
    for v in arr(&m["modules"])? {
        let k=text(v)?; let n=counts.entry(k.to_owned()).or_default(); *n+=1;
        let prefix=format!("{mid}/{k}.{n}");
        let def=lib["modules"].get(k).ok_or_else(||format!("unknown module {k}"))?;
        for r in arr(&def[0])? {
            let name=text(&r[0])?; let family=text(&r[1])?;
            if lib["parts"].get(family).is_none(){return Err(format!("unknown family {family}"))}
            out.push(Role{id:format!("{prefix}/{name}"),module:prefix.clone(),family:family.into(),quantity:r[2].clone()});
        }
    }
    Ok(out)
}
fn quantity(v:&Value, binding:Option<&Value>, inputs:&Value)->R<Option<u64>> {
    if let Some(n)=v.as_u64(){return if n>0{Ok(Some(n))}else{Err("zero role count".into())}}
    let Some(k)=binding else{return Ok(None)};
    let x=inputs.get(text(k)?).ok_or_else(||"missing count input".to_owned())?;
    let n=x["value"].as_f64().ok_or_else(||"count value absent".to_owned())?;
    if x["unit"]!="1"||!n.is_finite()||n<1.0||n.fract()!=0.0||n>u32::MAX as f64{return Err("count must be positive integer in unit 1".into())}
    if x["source"].as_str().map(str::is_empty).unwrap_or(true){return Err("count lacks provenance".into())}
    Ok(Some(n as u64))
}
/// Exact search of a caller-supplied finite design set, not arbitrary inferred bounds.
/// Candidate inputs are SI values. A candidate with an unknown or failed check is never selected.
pub fn search_role(lib:&Value,family:&str,base:&Value,variable:&str,candidates:&Value,objective:&str)->R<Value>{
    let f=lib["parts"].get(family).ok_or_else(||"unknown part family".to_owned())?;
    if f["units"].get(variable).is_none(){return Err("unknown design variable".into())}
    let rows=arr(candidates)?;if rows.is_empty()||rows.len()>100_000{return Err("candidate set must contain 1..100000 entries".into())}
    let mut env0=BTreeMap::new();for k in arr(&f["inputs"])?{let k=text(k)?;if k==variable{continue}let v=base.get(k).ok_or_else(||format!("unbound {k}"))?.as_f64().ok_or_else(||format!("non-numeric {k}"))?;if !v.is_finite(){return Err("nonfinite input".into())}env0.insert(k.to_owned(),v);}
    let mut best:Option<(f64,f64)>=None;let mut passed=0usize;let mut rejected=0usize;
    for c in rows{let x=c.as_f64().ok_or_else(||"non-numeric candidate".to_owned())?;if !x.is_finite(){return Err("nonfinite candidate".into())}let mut e=env0.clone();e.insert(variable.to_owned(),x);let mut valid=true;
        for p in arr(&f["program"])?{match eval(&p[2],&e){Ok(v)=>{e.insert(text(&p[0])?.to_owned(),v);},Err(_)=>{valid=false;break}}}
        if valid{for p in arr(&f["assertions"])?{if !matches!(eval(&p[1],&e),Ok(v) if v==1.0){valid=false;break}}}
        let score=if valid{e.get(objective).copied()}else{None};
        if let Some(y)=score{passed+=1;if best.map(|(old,_)|y<old).unwrap_or(true){best=Some((y,x));}}else{rejected+=1;}
    }
    Ok(json!({"family":family,"variable":variable,"objective":objective,"candidates":rows.len(),"screen_feasible":passed,"rejected":rejected,"best":best.map(|(score,x)|json!({"value":x,"objective":score})),"proof":"minimum among supplied candidates passing only the implemented screens","release":false}))
}
/// Interval fit check on actual supplied mating limits. No invented ISO fit grade.
/// Every input is a named value from the existing worker document, including tolerance limits.
fn fit_check(inputs:&Value,r:&Value)->R<Value>{
    let keys=["bore_min","bore_max","shaft_min","shaft_max","gap_min","gap_max"];
    let mut n=[0.0;6];let mut deps=Vec::new();let mut missing=Vec::new();
    for (i,k) in keys.iter().enumerate(){let id=text(&r[*k])?;deps.push(id);if let Some(x)=inputs.get(id){
        let v=x["value"].as_f64().ok_or_else(||format!("{id}: number required"))?;
        if !v.is_finite()||x["unit"]!="m"||x["source"].as_str().map(str::is_empty).unwrap_or(true){return Err(format!("{id}: provenance and SI length required"))}n[i]=v;
    }else{missing.push(id);}}
    if !missing.is_empty(){return Ok(json!({"id":r["id"],"status":"unresolved","missing":missing,"depends_on":deps}))}
    if n[0]<=0.0||n[2]<=0.0||n[0]>n[1]||n[2]>n[3]||n[4]>n[5]{return Err("invalid fit intervals".into())}
    let lo=n[0]-n[3];let hi=n[1]-n[2];
    Ok(json!({"id":r["id"],"status":if lo>=n[4]&&hi<=n[5]{"screen_pass"}else{"screen_fail"},"worst_case_gap_m":[lo,hi],"required_gap_m":[n[4],n[5]],"depends_on":deps,"qualification":"dimensional interval only; temperature, load, surface, assembly and wear remain separate"}))
}

/// Emit a native hollow-section feature program for any explicitly bound box-section role.
/// Parameter names derive from the stable role identity; no geometry is computed here.
fn portal_native_program(role_id:&str,family:&str,bound:&Map<String,Value>,provenance:&Map<String,Value>,checks:&[Value],holes:Option<&Value>,inputs:&Map<String,Value>,revision:u64)->Option<Value>{
    if family!="box_section" && family!="plate" { return None; }
    let base=if role_id=="P01/railportal.1/load_path" {"P01_RailPortal".to_owned()} else {format!("MC_{}",role_id.chars().map(|c|if c.is_ascii_alphanumeric(){c}else{'_'}).collect::<String>())};
    if base.len()>58 {return Some(json!({"status":"unsupported role identifier","commands":[],"source_worker_revision":revision,"native_document_revision":null,"release":false}));}
    let specs:Vec<(&str,String)>=if family=="plate" {vec![("L",format!("{base}_L")),("b",format!("{base}_b")),("t",format!("{base}_t"))]} else {vec![("L",format!("{base}_L")),("b",format!("{base}_b")),("h",format!("{base}_h")),("t",format!("{base}_t"))]};
    let mut hole_rows=Vec::new(); let mut hole_bindings=Vec::new(); let mut holes_tracked=true;
    if let Some(value)=holes {
        let Some(items)=value.as_array() else {return Some(json!({"status":"invalid hole pattern","commands":[],"source_worker_revision":revision,"native_document_revision":null,"release":false}));};
        if items.len()>64{return Some(json!({"status":"hole pattern exceeds 64 circles","commands":[],"source_worker_revision":revision,"native_document_revision":null,"release":false}));}
        for item in items {
            let names=["x","y","r"];
            let mut values=[0.0;3]; let mut row=Map::new(); let mut bound_count=0;
            for (i,key) in names.iter().enumerate() {
                if let Some(id)=item.get(*key).and_then(Value::as_str) {
                    let Some(v)=inputs.get(id) else {return Some(json!({"status":"unresolved hole input","commands":[],"source_worker_revision":revision,"release":false}));};
                    let Some(value)=v.get("value").and_then(Value::as_f64).filter(|x|x.is_finite()) else {return Some(json!({"status":"invalid hole input","commands":[],"source_worker_revision":revision,"release":false}));};
                    let Some(source)=v.get("source").and_then(Value::as_str).filter(|s|!s.trim().is_empty()) else {return Some(json!({"status":"missing hole input provenance","commands":[],"source_worker_revision":revision,"release":false}));};
                    if v.get("unit").and_then(Value::as_str)!=Some("m") {return Some(json!({"status":"invalid hole input unit","commands":[],"source_worker_revision":revision,"release":false}));}
                    values[i]=value; row.insert((*key).into(),json!({"input_id":id,"value":value,"source":source}));bound_count+=1;
                } else if let Some(value)=item.get(format!("{key}_m")).and_then(Value::as_f64).filter(|x|x.is_finite()) {values[i]=value;} else {return Some(json!({"status":"invalid hole pattern","commands":[],"source_worker_revision":revision,"release":false}));}
            }
            if values[2]<=0.0 {return Some(json!({"status":"invalid hole radius","commands":[],"source_worker_revision":revision,"release":false}));}
            if bound_count!=3 {holes_tracked=false;} hole_bindings.push(Value::Object(row));hole_rows.push((values[0],values[1],values[2]));
        }
    }
    let mut missing=Vec::new();
    for (local,_) in &specs {
        let Some(source)=provenance.get(*local) else {missing.push(*local);continue};
        if source["unit"]!="m"||source["value"].as_f64().filter(|x|x.is_finite()&&*x>0.0).is_none()||source["source"].as_str().filter(|x|!x.trim().is_empty()).is_none()||bound.get(*local).and_then(Value::as_str).is_none(){missing.push(*local);}
    }
    let required_checks: &[&str]=if family=="plate" {&["L>0","b>0","t>0"]} else {&["L>0","b>2*t","h>2*t","t>0"]};
    let invalid_checks:Vec<&str>=required_checks.iter().copied().filter(|condition|!checks.iter().any(|check|check["condition"]==*condition&&check["status"]=="pass")).collect();
    if !missing.is_empty()||!invalid_checks.is_empty(){return Some(json!({"status":"unresolved bindings or section validity","missing":missing,"unresolved_section_checks":invalid_checks,"commands":[],"source_worker_revision":revision,"native_document_revision":null,"release":false}));}
    let mut commands=Vec::new();let mut bindings=Map::new();let mut updates=Map::new();
    for (local,param) in &specs {
        let input_id=bound.get(*local)?.as_str()?;let input=provenance.get(*local)?;let value=input["value"].as_f64()?;let source=input["source"].as_str()?;
        commands.push(json!({"command":"parameters.add","params":{"name":param,"expression":format!("{value} m"),"unit":"m","comment":format!("Bound from validated input {input_id}")}}));
        updates.insert(param.clone(),json!(format!("{value} m")));bindings.insert((*local).into(),json!({"parameter":param,"input_id":input_id,"value":input["value"],"unit":"m","source":source}));
    }
    if family=="plate" && holes_tracked {
        if hole_rows.len()>14{return Some(json!({"status":"tracked hole limit exceeds native transaction check capacity","commands":[],"source_worker_revision":revision,"release":false}));}
        commands.push(json!({"command":"parameters.add","params":{"name":format!("{base}_HC"),"expression":format!("{} mm",hole_rows.len()),"unit":"mm","comment":"Tracked topology hole count"}}));
        for (i,(x,y,r)) in hole_rows.iter().enumerate() {for (axis,v) in [("X",x),("Y",y),("R",r)] {
            let name=format!("{base}_H{i:02}_{axis}");commands.push(json!({"command":"parameters.add","params":{"name":name,"expression":format!("{v} m"),"unit":"m","comment":"Tracked hole input"}}));updates.insert(name,json!(format!("{v} m")));
        }}
    }
    let sketch=format!("{base}_CrossSection");let body=if role_id=="P01/railportal.1/load_path" {"P01_RailPortal_Load_Path".to_owned()} else {format!("{base}_Body")};
    let l=&specs[0].1;let b=&specs[1].1;
    commands.push(json!({"command":"sketch.create","params":{"plane":"XY","name":sketch}}));
    if family=="plate" {
        let t=&specs[2].1;
        commands.push(json!({"command":"sketch.rectangle.two_point","params":{"p0":[0,0],"p1":[l,b],"connect":true}}));
        for (i,(x,y,radius)) in hole_rows.iter().enumerate() {let (px,py,pr)=if holes_tracked {(format!("{base}_H{i:02}_X"),format!("{base}_H{i:02}_Y"),format!("{base}_H{i:02}_R"))}else{(format!("{x} m"),format!("{y} m"),format!("{radius} m"))};commands.push(json!({"command":"sketch.circle.center","params":{"center":[px,py],"radius":pr}}));}
        commands.push(json!({"command":"sketch.finish","params":{}}));
        commands.push(json!({"command":"solid.extrude","params":{"sketch":sketch,"distance":t,"operation":"new","body_name":body}}));
    } else {
        let h=&specs[2].1;let t=&specs[3].1;
        commands.push(json!({"command":"sketch.rectangle.two_point","params":{"p0":[0,0],"p1":[b,h],"connect":true}}));
        commands.push(json!({"command":"sketch.rectangle.two_point","params":{"p0":[t,t],"p1":[format!("{b} - {t}"),format!("{h} - {t}")],"connect":true}}));
        commands.push(json!({"command":"sketch.finish","params":{}}));
        commands.push(json!({"command":"solid.extrude","params":{"sketch":sketch,"distance":l,"operation":"new","body_name":body}}));
    }
    Some(json!({"status":"candidate native feature program; execution and geometry checks pending","role_id":role_id,"source_worker_revision":revision,"native_document_revision":null,"native_revision_policy":"unbound; caller must inspect and bind the current native document identity and revision before applying","body_name":body,"input_bindings":bindings,"commands":commands,"holes_untracked":!hole_rows.is_empty()&&!holes_tracked,"hole_bindings":if holes_tracked {json!(hole_bindings)}else{json!([])},"update_commands":if holes_tracked{json!([{"command":"parameters.change","params":{"changes":updates}}])}else{json!([])},"unresolved":["mating interfaces, hole patterns and load transfer","end details, welds and manufacturing allowances","physical strength, stability, fatigue and inspection qualification"],"release":false}))
}
/// Pure calculation. Caller MUST check revision and commit with existing worker state engine.
/// inputs: named {value,unit,source}; bindings: role-id -> local input name -> named input ID.
/// No silent global same-name parameter aliasing. All missing engineering is visible.
pub fn compile_machine(lib:&Value, req:&Value)->R<Value> {
    if lib["version"]!=1{return Err("unsupported library version".into())}
    let mid=text(&req["machine"])?; let revision=req["revision"].as_u64().ok_or_else(||"revision required".to_owned())?;
    let m=lib["machines"].get(mid).ok_or_else(||format!("unknown machine {mid}"))?;
    let input=obj(&req["inputs"])?; let binding=obj(&req["bindings"])?;
    let roles=roles(lib,mid,m)?; let ids:BTreeSet<&str>=roles.iter().map(|r|r.id.as_str()).collect();
    for k in binding.keys(){if !ids.contains(k.as_str()){return Err(format!("unknown role binding {k}"))}}
    if let Some(h)=req.get("plate_holes") {for (k,holes) in obj(h)? {if !ids.contains(k.as_str()){return Err(format!("unknown plate role {k}"));}let _=arr(holes)?;}}

    if let Some(q)=req.get("quantity_bindings") { for k in obj(q)?.keys(){if !ids.contains(k.as_str()){return Err(format!("unknown quantity binding {k}"))}} }
    let empty=Map::new(); let mut out=Vec::new(); let mut bom=Vec::new(); let mut interfaces=BTreeMap::<String,Value>::new();
    let (mut check_pass,mut check_fail,mut check_unknown,mut missing_count,mut route_count)=(0,0,0,0,0);
    for r in roles {
        let def=&lib["parts"][r.family.as_str()]; let mut env=BTreeMap::new(); let mut missing=Vec::new(); let mut deps=BTreeSet::new(); let mut provenance=Map::new(); let mut sensor_unit:Option<String>=None;
        let local=match binding.get(r.id.as_str()){Some(v)=>obj(v)?,None=>&empty};
        let mut bound_input_ids=Map::new();
        for (k,v) in local {if def["units"].get(k.as_str()).is_none(){return Err(format!("{}: unexpected variable {k}",r.id))} let _=text(v)?;}
        for k in arr(&def["inputs"])? {
            let name=text(k)?; let expected=text(&def["units"][name])?;
            let Some(b)=local.get(name) else{missing.push(json!({"name":name,"unit":expected}));continue};
            let target=text(b)?;
            let Some(x)=input.get(target) else{missing.push(json!({"name":name,"unit":expected,"input_id":target}));continue};
            let value=x["value"].as_f64().ok_or_else(||format!("{target}: numeric value required"))?;
            let supplied=x["unit"].as_str().ok_or_else(||format!("{target}: unit required"))?;
            let unit_ok=if expected=="same"{if supplied.is_empty()||supplied=="same"{false}else if let Some(old)=&sensor_unit{old==supplied}else{sensor_unit=Some(supplied.to_owned());true}}else{supplied==expected};
            if !value.is_finite()||!unit_ok||x["source"].as_str().map(str::is_empty).unwrap_or(true){return Err(format!("{target}: invalid value, unit or provenance; expected {expected}"))}
            if expected=="1"&&matches!(name,"n"|"z")&&(value<1.0||value.fract()!=0.0){return Err(format!("{target}: positive integer required"))}
            env.insert(name.into(),value);deps.insert(target.to_owned());provenance.insert(name.into(),x.clone());
            bound_input_ids.insert(name.into(),json!(target));
        }
        let mut derived=Map::new();let mut errors=Map::new();let mut checks=Vec::new();
        for p in arr(&def["program"])? {let name=text(&p[0])?;match eval(&p[2],&env){Ok(v)=>{env.insert(name.into(),v);derived.insert(name.into(),json!(v));},Err(e)=>{errors.insert(name.into(),json!(e));}}}
        for p in arr(&def["assertions"])? {let name=text(&p[0])?;let c=match eval(&p[1],&env){Ok(v) if v==1.0=>{check_pass+=1;json!({"condition":name,"status":"pass"})},Ok(_)=>{check_fail+=1;json!({"condition":name,"status":"fail"})},Err(e)=>{check_unknown+=1;json!({"condition":name,"status":"unresolved","reason":e})}};checks.push(c);}
        let qb=req["quantity_bindings"].get(r.id.as_str()); let count=quantity(&r.quantity,qb,&req["inputs"])?;
        if let Some(k)=qb.and_then(Value::as_str){deps.insert(k.to_owned());}
        let routes=arr(&def["route"])?;route_count+=routes.len();
        let route:Vec<Value>=routes.iter().enumerate().map(|(i,x)|json!({"operation_index":i+1,"operation":x["operation"],"providers_OR":x["candidates"],"status":"candidate only; machine envelope, material, tolerance, setup, access, tooling and inspection not qualified"})).collect();
        missing_count+=missing.len();
        let kind=r.module.split('/').last().unwrap_or("").split('.').next().unwrap_or("");
        interfaces.entry(r.module.clone()).or_insert_with(||json!({"contract":lib["modules"][kind][1],"status":"explicit physical port bindings unresolved"}));
        bom.push(json!({"part_role_id":r.id,"family":r.family,"quantity":count,"quantity_expression":r.quantity,"gross_screen_mass_kg":derived.get("mass"),"material_contract":def["material"],"material_grade":null,"status":"candidate role; not a released part"}));
        let hole_pattern=req.get("plate_holes").and_then(Value::as_object).and_then(|h|h.get(&r.id));
        if hole_pattern.is_some() && r.family!="plate" {return Err(format!("{}: hole pattern requires a plate role",r.id));}
        let native_program=portal_native_program(&r.id,&r.family,&bound_input_ids,&provenance,&checks,hole_pattern,input,revision);
        let program_ready=native_program.as_ref().is_some_and(|p|p["status"].as_str().is_some_and(|s|s.starts_with("candidate")));
        out.push(json!({"part_role_id":r.id,"family":r.family,"module":r.module,"depends_on":deps,"input_provenance":provenance,"missing_inputs":missing,"derived":derived,"unresolved_equations":errors,"checks":checks,"geometry_contract":def["geometry"],"native_geometry":null,"native_command_program":native_program,"geometry_status":if program_ready{"candidate native program generated; execution and geometry verification pending"}else{"unresolved: no complete native feature program"},"qualification":def["qualification"],"manufacturing_operations_AND":route,"release":false}));
    }
    let mut fits=Vec::new();if let Some(r)=req.get("fits"){for x in arr(r)?{fits.push(fit_check(&req["inputs"],x)?);}}
    Ok(json!({"machine":mid,"name":m["name"],"revision":revision,"source":m["source"],"parts":out,"interfaces":interfaces,"fit_screens":fits,"bom":bom,"summary":{"part_roles":out.len(),"missing_input_slots":missing_count,"numeric_pass":check_pass,"numeric_fail":check_fail,"numeric_unknown":check_unknown,"native_geometry_count":0,"unqualified_operation_groups":route_count},"release":false,"release_blocker":"candidate topology, unbound interfaces, native geometry lowering and unqualified manufacturing; no production release"}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn arithmetic(){assert_eq!(eval(&json!([2,3,"^",4,"+"]),&BTreeMap::new()).unwrap(),12.0);assert!(eval(&json!([1,0,"/"]),&BTreeMap::new()).is_err());assert!(eval(&json!(["missing"]),&BTreeMap::new()).is_err());}
    #[test]fn published_press(){let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();let req:Value=serde_json::from_str(include_str!("../examples/OL9000CS.json")).unwrap();let a=compile_machine(&lib,&req).unwrap();let p=a["parts"].as_array().unwrap().iter().find(|p|p["derived"]["stress"].is_number()).unwrap();assert!((p["derived"]["stress"].as_f64().unwrap()-95_229_899.8335).abs()<100.0);assert_eq!(a["release"],false);}
    #[test]fn all_scope(){let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();let mut total=0;for (id,m) in obj(&lib["machines"]).unwrap(){let r=roles(&lib,id,m).unwrap();let n=m["source"]["part_role_count"].as_str().or_else(||m["source"]["part_roles"].as_str()).unwrap().parse::<usize>().unwrap();assert_eq!(r.len(),n,"{id}");total+=n;}assert_eq!(total,39324);}
    #[test]fn rejects_unit(){let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();let mut req:Value=serde_json::from_str(include_str!("../examples/OL9000CS.json")).unwrap();req["inputs"]["d"]["unit"]=json!("mm");assert!(compile_machine(&lib,&req).is_err());}
    #[test]fn portal_screen_and_finite_search_match_independent_audit(){
        let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();
        let req:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        let result=compile_machine(&lib,&req).unwrap();
        let rail=result["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]=="P01/railportal.1/load_path").unwrap();
        assert!((rail["derived"]["mass"].as_f64().unwrap()-1805.5).abs()<1e-8);
        assert!((rail["derived"]["delta"].as_f64().unwrap()-4.940103722198414e-5).abs()<1e-15);
        let program=rail["native_command_program"].as_object().unwrap();
        assert_eq!(program["source_worker_revision"],0);
        assert_eq!(program["native_document_revision"],Value::Null);
        assert_eq!(program["commands"].as_array().unwrap().len(),9);
        assert_eq!(program["update_commands"][0]["command"],"parameters.change");
        assert_eq!(program["update_commands"][0]["params"]["changes"]["P01_RailPortal_b"],"0.5 m");
        assert_eq!(program["commands"][0]["command"],"parameters.add");
        assert_eq!(program["commands"][4]["command"],"sketch.create");
        assert_eq!(program["commands"][5]["command"],"sketch.rectangle.two_point");
        assert_eq!(program["commands"][6]["params"]["p1"][0],"P01_RailPortal_b - P01_RailPortal_t");
        assert_eq!(program["commands"][8]["command"],"solid.extrude");
        assert_eq!(rail["native_geometry"],Value::Null);
        assert_eq!(rail["release"],false);
        assert_eq!(result["release"],false);
        let search:Value=serde_json::from_str(include_str!("../examples/bridge_search.json")).unwrap();
        let result=search_role(&lib,text(&search["family"]).unwrap(),&search["base"],text(&search["variable"]).unwrap(),&search["candidates"],text(&search["objective"]).unwrap()).unwrap();
        assert_eq!(result["candidates"],950);assert_eq!(result["screen_feasible"],493);
        assert_eq!(result["best"]["value"],0.508);assert!((result["best"]["objective"].as_f64().unwrap()-1504.06).abs()<1e-8);
    }
    #[test]fn box_sections_generate_unique_native_programs_across_machine_roles(){
        let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();
        let original:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        for (machine,role) in [("P02","P02/base.1/load_path"),("P03","P03/base.1/load_path"),("P04","P04/base.1/load_path")] {
            let mut req=original.clone();req["machine"]=json!(machine);req["bindings"]=json!({(role):{"L":"L","b":"b","h":"h","t":"t","rho":"rho","E":"E","F":"F","delta_lim":"delta_lim","sigma_lim":"sigma_lim"}});
            let result=compile_machine(&lib,&req).unwrap();let r=result["parts"].as_array().unwrap().iter().find(|r|r["part_role_id"]==role).unwrap();
            let p=&r["native_command_program"];assert_eq!(p["commands"].as_array().unwrap().len(),9);assert_eq!(p["role_id"],role);assert_eq!(p["release"],false);
            assert!(p["input_bindings"]["L"]["parameter"].as_str().unwrap().starts_with(&format!("MC_{machine}_")));
        }
        let mut seen=BTreeSet::new();
        for (id,m) in obj(&lib["machines"]).unwrap(){for role in roles(&lib,id,m).unwrap(){if role.family=="box_section" {let key=role.id.chars().map(|c|if c.is_ascii_alphanumeric(){c}else{'_'}).collect::<String>();assert!(key.len()<=55);assert!(seen.insert(key),"identifier collision: {}",role.id);}}}
    }
    #[test]fn shared_plate_generator_requires_explicit_positive_dimensions(){
        let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();
        let mut req:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        for (machine,role) in [("P01","P01/datum.1/support"),("P02","P02/base.1/webs")] {
            req["machine"]=json!(machine);req["bindings"]=json!({(role):{"L":"L","b":"b","t":"t","rho":"rho"}});
            let result=compile_machine(&lib,&req).unwrap();let part=result["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]==role).unwrap();
            let program=&part["native_command_program"];assert_eq!(program["commands"].as_array().unwrap().len(),8);assert_eq!(program["role_id"],role);assert_eq!(program["release"],false);
        }
        req["inputs"]["t"]["value"]=json!(-1.0);let result=compile_machine(&lib,&req).unwrap();let p=result["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]=="P02/base.1/webs").unwrap();assert_eq!(p["native_command_program"]["commands"],json!([]));
    }
    #[test]fn supplied_plate_holes_are_lowered_but_not_silently_reused(){
        let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();
        let mut req:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        req["bindings"]=json!({"P01/datum.1/support":{"L":"L","b":"b","t":"t","rho":"rho"}});
        req["plate_holes"]=json!({"P01/datum.1/support":[{"x_m":0.02,"y_m":0.02,"r_m":0.005}]});
        let result=compile_machine(&lib,&req).unwrap();let part=result["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]=="P01/datum.1/support").unwrap();let program=&part["native_command_program"];
        assert_eq!(program["holes_untracked"],true);assert_eq!(program["update_commands"],json!([]));assert!(program["commands"].as_array().unwrap().iter().any(|c|c["command"]=="sketch.circle.center"));
    }
    #[test]fn portal_native_program_requires_complete_si_provenance(){
        let lib:Value=serde_json::from_str(include_str!("../data/library.json")).unwrap();
        let mut req:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        req["inputs"].as_object_mut().unwrap().remove("b");
        let result=compile_machine(&lib,&req).unwrap();
        let rail=result["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]=="P01/railportal.1/load_path").unwrap();
        assert_eq!(rail["native_command_program"]["status"],"unresolved bindings or section validity");
        assert_eq!(rail["native_command_program"]["commands"],json!([]));
        req["inputs"]["b"]=json!({"value":0.5,"unit":"mm","source":"bad unit fixture"});
        assert!(compile_machine(&lib,&req).is_err());
        let mut invalid:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        invalid["inputs"]["t"]["value"]=json!(0.25);
        let result=compile_machine(&lib,&invalid).unwrap();
        let rail=result["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]=="P01/railportal.1/load_path").unwrap();
        assert_eq!(rail["native_command_program"]["commands"],json!([]));
        assert!(rail["native_command_program"]["unresolved_section_checks"].as_array().unwrap().iter().any(|x|x=="b>2*t"));
    }
}
