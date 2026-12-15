use serde_json::{json, Map, Value};
use std::collections::{BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

fn obj<'a>(v: &'a Value, k: &str) -> Result<&'a Map<String, Value>, String> {
    v.get(k).and_then(Value::as_object).ok_or_else(|| format!("{k} must be an object"))
}
fn obj_mut<'a>(v: &'a mut Value, k: &str) -> Result<&'a mut Map<String, Value>, String> {
    v.get_mut(k).and_then(Value::as_object_mut).ok_or_else(|| format!("{k} must be an object"))
}
fn rev(v: &Value) -> Result<u64, String> {
    if v.get("doc_id").and_then(Value::as_str).filter(|s| !s.is_empty()).is_none() { return Err("doc_id missing".into()); }
    v.get("rev").and_then(Value::as_u64).ok_or_else(|| "rev must be a nonnegative integer".into())
}
fn numeric(v: &Value) -> Option<f64> { v.as_f64().or_else(|| v.get("value").and_then(Value::as_f64)) }
fn synthesis_input_ids(request:&Value)->BTreeSet<String> {
    let mut ids:BTreeSet<String>=request.get("bindings").and_then(Value::as_object).into_iter().flat_map(|bindings|bindings.values()).filter_map(Value::as_object).flat_map(|local|local.values()).filter_map(Value::as_str).map(str::to_owned).collect();
    ids.extend(request.get("plate_holes").and_then(Value::as_object).into_iter().flat_map(|roles|roles.values()).filter_map(Value::as_array).flat_map(|holes|holes.iter()).flat_map(|hole|["x","y","r"].into_iter().filter_map(move |key|hole.get(key).and_then(Value::as_str))).map(str::to_owned));
    ids.extend(request.get("quantity_bindings").and_then(Value::as_object).into_iter().flat_map(|bindings|bindings.values()).filter_map(Value::as_str).map(str::to_owned));
    ids.extend(request.get("fits").and_then(Value::as_array).into_iter().flat_map(|fits|fits.iter()).flat_map(|fit|["bore_min","bore_max","shaft_min","shaft_max","gap_min","gap_max"].into_iter().filter_map(move |key|fit.get(key).and_then(Value::as_str))).map(str::to_owned));
    ids
}
fn next_rev(v: &mut Value, old: u64) -> Result<(), String> {
    v["rev"] = json!(old.checked_add(1).ok_or("revision overflow")?); Ok(())
}
pub fn load(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if bytes.len() > 8 * 1024 * 1024 { return Err("state exceeds 8 MiB".into()); }
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    rev(&v)?; for k in ["inputs", "nodes", "outputs", "checks", "bom", "routes"] { obj(&v, k)?; }
    Ok(v)
}
pub fn save(path: &Path, v: &Value) -> Result<(), String> {
    let parent = path.parent().unwrap_or(Path::new("."));
    let tmp = parent.join(format!(".machine-state-{}-{}.tmp", std::process::id(), rev(v)?));
    let result = (|| { let mut f=OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
        serde_json::to_writer(&mut f,v).map_err(|e|e.to_string())?; f.write_all(b"\n").map_err(|e|e.to_string())?;
        f.sync_all().map_err(|e|e.to_string())?; fs::rename(&tmp,path).map_err(|e|e.to_string())?; Ok(()) })();
    if result.is_err(){let _=fs::remove_file(tmp);} result
}
pub fn apply(v: &mut Value, expected: u64, changes: &Value) -> Result<Value, String> {
    let old=rev(v)?; if old!=expected {return Err(format!("revision mismatch: expected {expected}, actual {old}"));}
    let changes=changes.as_object().ok_or("changes must be an object")?;
    if changes.is_empty(){return Err("changes are empty".into());}
    let nodes=obj(v,"nodes")?;
    for (name,value) in changes { if nodes.get(name).and_then(|n|n.get("op")).and_then(Value::as_str)!=Some("input") {return Err(format!("{name} is not an input node"));}
        if value.as_f64().filter(|x|x.is_finite()).is_none(){return Err(format!("{name} must be a finite number"));} }
    let nodes=obj(v,"nodes")?.clone();
    let mut dirty: BTreeSet<String> = v.get("dirty").and_then(Value::as_array).map(|a|a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
    for (name,value) in changes {
        let inputs=obj_mut(v,"inputs")?;
        if let Some(existing)=inputs.get_mut(name).filter(|x|x.is_object()) {
            existing["value"]=value.clone();
            let old_source=existing.get("source").and_then(Value::as_str).map(str::to_owned);
            if let Some(source)=old_source { let mut history=existing.get("source_history").and_then(Value::as_array).cloned().unwrap_or_default();history.push(json!(source));existing["source_history"]=json!(history); }
            existing["source"]=json!("user edit via worker apply");
        }
        else { inputs.insert(name.clone(),value.clone()); }
        dirty.insert(name.clone());
    }
    let mut affected=dirty.clone();
    loop {
        let previous=affected.len();
        for (name,node) in &nodes {
            if node.get("deps").and_then(Value::as_array).map(|deps|deps.iter().filter_map(Value::as_str).any(|dep|affected.contains(dep))).unwrap_or(false) { affected.insert(name.clone()); }
        }
        if affected.len()==previous {break;}
    }
    for name in &affected { if let Some(outputs)=v.get_mut("outputs").and_then(Value::as_object_mut){outputs.remove(name);} }
    if let Some(checks)=v.get_mut("checks").and_then(Value::as_object_mut) { for check in checks.values_mut(){let impacted=[check.get("lhs").and_then(Value::as_str),check.get("rhs").and_then(Value::as_str)].into_iter().flatten().any(|id|affected.contains(id));if impacted{check["status"]=json!("unknown");}} }
    for key in ["bom","routes"] { if let Some(records)=v.get_mut(key).and_then(Value::as_object_mut) {for record in records.values_mut(){if record.get("value_node").and_then(Value::as_str).map(|id|affected.contains(id)).unwrap_or(false){if let Some(obj)=record.as_object_mut(){obj.remove("resolved_value");}}}} }
    // A synthesis result is revision-bound. Any accepted source edit invalidates it immediately.
    v.as_object_mut().ok_or("state must be an object")?.remove("machine_synthesis_result");
    v["dirty"]=json!(dirty); next_rev(v,old)?; Ok(json!({"doc_id":v["doc_id"],"rev":v["rev"],"changed":changes.keys().collect::<Vec<_>>() }))
}
fn visit(name:&str,nodes:&Map<String,Value>,seen:&mut BTreeSet<String>,active:&mut BTreeSet<String>,order:&mut Vec<String>) -> Result<(),String> {
    if seen.contains(name){return Ok(());} if !active.insert(name.to_owned()){return Err(format!("cycle at {name}"));}
    let node=nodes.get(name).ok_or_else(||format!("missing node {name}"))?;
    if let Some(deps)=node.get("deps").and_then(Value::as_array) {for dep in deps {visit(dep.as_str().ok_or("dependency must be string")?,nodes,seen,active,order)?;}}
    active.remove(name);seen.insert(name.to_owned());order.push(name.to_owned());Ok(())
}
pub fn evaluate(v:&mut Value,expected:u64)->Result<Value,String>{
    let old=rev(v)?;if old!=expected{return Err(format!("revision mismatch: expected {expected}, actual {old}"));}
    let nodes=obj(v,"nodes")?.clone();if nodes.len()>4096{return Err("too many nodes".into());}
    let inputs=obj(v,"inputs")?.clone();let mut outputs=obj(v,"outputs")?.clone();
    let mut dirty:BTreeSet<String>=v.get("dirty").and_then(Value::as_array).map(|x|x.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
    let (mut seen,mut active,mut order)=(BTreeSet::new(),BTreeSet::new(),Vec::new());for name in nodes.keys(){visit(name,&nodes,&mut seen,&mut active,&mut order)?;}
    let mut unresolved=Vec::new();let mut recomputed=Vec::new();
    for name in order {let n=&nodes[&name];let op=n.get("op").and_then(Value::as_str).ok_or_else(||format!("{name}: op missing"))?;
        let deps:Vec<&str>=n.get("deps").and_then(Value::as_array).map(|x|x.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let stale=dirty.contains(&name)||!outputs.contains_key(&name)||deps.iter().any(|d|dirty.contains(*d));if !stale {continue;}
        dirty.insert(name.clone());recomputed.push(name.clone());let value=match op {
            "input"=>inputs.get(&name).and_then(numeric),
            "add"|"multiply"|"subtract"|"divide"=>{if deps.len()!=2{return Err(format!("{name}: {op} needs 2 dependencies"));}
                match (outputs.get(deps[0]).and_then(numeric),outputs.get(deps[1]).and_then(numeric)) {
                    (Some(a),Some(b))=>match op {"add"=>Some(a+b),"multiply"=>Some(a*b),"subtract"=>Some(a-b),"divide" if b!=0.0=>Some(a/b),_=>None},_=>None}},
            "bearing_life_hours"=>{
                if deps.len()!=3{return Err(format!("{name}: bearing_life_hours requires rating_N, load_N, speed_rpm"));}
                let kind=match n.get("bearing_kind").and_then(Value::as_str){Some("ball")=>solidcraft_machines_mechanics::engineering_bearing::BearingKind::Ball,Some("roller")=>solidcraft_machines_mechanics::engineering_bearing::BearingKind::Roller,_=>return Err(format!("{name}: bearing_kind must be ball or roller"))};
                for (index,unit) in ["N","N","rpm"].iter().enumerate(){if let Some(input)=inputs.get(deps[index]).filter(|x|x.is_object()){if input.get("unit").and_then(Value::as_str)!=Some(*unit){return Err(format!("{name}: {} must have unit {unit}",deps[index]));}}}
                let get=|index:usize|outputs.get(deps[index]).and_then(numeric);
                match (get(0),get(1),get(2)){(Some(rating),Some(load),Some(speed))=>solidcraft_machines_mechanics::engineering_bearing::screen(solidcraft_machines_mechanics::engineering_bearing::BearingInput{kind,dynamic_rating_n:rating,equivalent_dynamic_load_n:load,speed_rpm:speed,required_life_hours:1.0}).ok().map(|x|x.basic_life_hours),_=>None}
            },
            _=>return Err(format!("{name}: unsupported op {op}")),};
        match value.filter(|x|x.is_finite()){Some(x)=>{outputs.insert(name.clone(),json!(x));},None=>{outputs.remove(&name);unresolved.push(format!("{name}: missing or invalid input"));}}
    }
    // Reassess every unresolved input, including on an unchanged run.
    for (name,n) in &nodes {if n.get("op").and_then(Value::as_str)==Some("input") && inputs.get(name).and_then(numeric).is_none(){let msg=format!("{name}: missing or invalid input");if !unresolved.contains(&msg){unresolved.push(msg);}}}
    let mut checks=obj(v,"checks")?.clone();
    for (id,c) in &mut checks {if !c.is_object(){return Err(format!("{id}: check must be an object"));}let lhs=c.get("lhs").and_then(Value::as_str).ok_or_else(||format!("{id}: lhs missing"))?;let rhs=c.get("rhs").and_then(Value::as_str).ok_or_else(||format!("{id}: rhs missing"))?;
        let status=match(outputs.get(lhs).and_then(Value::as_f64),outputs.get(rhs).and_then(Value::as_f64)){(Some(a),Some(b))=>if a<=b{"pass"}else{"fail"},_=>"unknown"};c["status"]=json!(status);if status=="unknown"{unresolved.push(format!("check {id}: missing input"));}}
    for key in ["bom","routes"] {let mut records=obj(v,key)?.clone();for (id,r) in &mut records {if !r.is_object(){return Err(format!("{key} {id}: record must be an object"));}if let Some(node)=r.get("value_node").and_then(Value::as_str).map(str::to_owned){if let Some(x)=outputs.get(&node){r["resolved_value"]=x.clone();}else{if let Some(o)=r.as_object_mut(){o.remove("resolved_value");}unresolved.push(format!("{key} {id}: {node} unresolved"));}}}v[key]=Value::Object(records);}
    v["outputs"]=Value::Object(outputs);v["checks"]=Value::Object(checks);v["unresolved"]=json!(unresolved);v["dirty"]=json!([]);
    let committed_rev=old.checked_add(1).ok_or("revision overflow")?;
    if let Some(spec)=v.get("machine_synthesis").cloned() {
        let mut request=spec;
        if !request.is_object(){return Err("machine_synthesis must be an object".into());}
        request["revision"]=json!(committed_rev);
        // Refresh explicitly named bindings from validated state inputs when they carry the
        // required unit and provenance; otherwise retain the request's explicit source record.
        let names=synthesis_input_ids(&request);
        if let (Some(req_inputs),Some(state_inputs))=(request.get_mut("inputs").and_then(Value::as_object_mut),v.get("inputs").and_then(Value::as_object)) {
            for id in names {
                if let Some(value)=state_inputs.get(&id).filter(|x|x.get("value").and_then(Value::as_f64).is_some()&&x.get("unit").and_then(Value::as_str).is_some()&&x.get("source").and_then(Value::as_str).filter(|s|!s.is_empty()).is_some()) {
                    req_inputs.insert(id,value.clone());
                } else {
                    // A sample packet may contain illustrative numbers. Missing validated
                    // document values stay absent so the synthesis result reports them unknown.
                    req_inputs.remove(&id);
                }
            }
        }
        let library:Value=serde_json::from_str(include_str!("../data/library.json")).map_err(|e|e.to_string())?;
        let result=crate::machine_synthesis::compile_machine(&library,&request)?;
        v["machine_synthesis_result"]=result;
    }
    next_rev(v,old)?;
    Ok(json!({"doc_id":v["doc_id"],"rev":v["rev"],"recomputed":recomputed,"unresolved_count":v["unresolved"].as_array().map_or(0, |items| items.len()),"unresolved":v["unresolved"]}))
}
pub fn telemetry(v:&Value,command:&str,elapsed_ms:f64,status:&str){
    let path=std::env::var("SC_LOOP_METRICS").unwrap_or_else(|_|"/Users/rjack/Documents/Codex/2026-12-11/l/work/loop_metrics.jsonl".into());
    let p=Path::new(&path);if fs::metadata(p).map(|m|m.len()>=8*1024*1024).unwrap_or(false){return;}
    let row=json!({"doc_id":v.get("doc_id"),"rev":v.get("rev"),"command":command,"exec_ms":elapsed_ms,"status":status,"build_ms":null,"peak_rss_mb":null,"changed_files":null});
    if let Ok(mut f)=OpenOptions::new().create(true).append(true).open(p){let _=writeln!(f,"{row}");}
}

#[cfg(test)]
mod synthesis_integration_tests {
    use super::*;

    #[test]
    fn bearing_node_recomputes_with_load_and_missing_inputs_remain_unknown() {
        let mut v=json!({"doc_id":"bearing","rev":0,"inputs":{"rating":10000,"load":1000,"speed":1000,"minimum":10000},"nodes":{"rating":{"op":"input"},"load":{"op":"input"},"speed":{"op":"input"},"minimum":{"op":"input"},"life":{"op":"bearing_life_hours","bearing_kind":"ball","deps":["rating","load","speed"]}},"outputs":{},"checks":{"required":{"lhs":"minimum","rhs":"life"}},"bom":{},"routes":{},"unresolved":[]});
        evaluate(&mut v,0).unwrap();assert!((v["outputs"]["life"].as_f64().unwrap()-16666.666666666668).abs()<1e-7);assert_eq!(v["checks"]["required"]["status"],"pass");
        let mut bad=v.clone();bad["inputs"]["speed"]=json!({"value":1000,"unit":"m"});bad["dirty"]=json!(["speed"]);assert!(evaluate(&mut bad,1).unwrap_err().contains("rpm"));
        apply(&mut v,1,&json!({"load":2000})).unwrap();assert_eq!(v["checks"]["required"]["status"],"unknown");evaluate(&mut v,2).unwrap();assert!((v["outputs"]["life"].as_f64().unwrap()-2083.3333333333335).abs()<1e-7);assert_eq!(v["checks"]["required"]["status"],"fail");
    }

    #[test]
    fn run_commits_revision_bound_result_and_apply_invalidates_it() {
        let request:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        let mut state=json!({"doc_id":"portal-test","rev":4,"inputs":{},"nodes":{},"outputs":{},"checks":{},"bom":{},"routes":{},"machine_synthesis":request});
        let receipt=evaluate(&mut state,4).unwrap();
        assert_eq!(receipt["rev"],5);
        assert_eq!(state["machine_synthesis_result"]["revision"],5);
        assert!(state["machine_synthesis_result"]["summary"]["missing_input_slots"].as_u64().unwrap()>0);
        state["nodes"]["source"] = json!({"op":"input"});
        assert!(apply(&mut state,5,&json!({"source":1})).is_ok());
        assert!(state.get("machine_synthesis_result").is_none());
    }

    #[test]
    fn changing_bound_dimension_preserves_provenance_and_recomputes_screen() {
        let mut request:Value=serde_json::from_str(include_str!("../examples/portal_bridge_screen.json")).unwrap();
        let mut inputs=request["inputs"].as_object().unwrap().clone();
        for input in inputs.values_mut() { input["source"]=json!("test fixture source"); }
        request["inputs"]=Value::Object(inputs.clone());
        let mut state=json!({"doc_id":"portal-test","rev":10,"inputs":inputs,"nodes":{"L":{"op":"input"},"mass_node":{"op":"multiply","deps":["L","L"]},"unrelated":{"op":"input"}},"outputs":{},"checks":{"load_check":{"lhs":"mass_node","rhs":"limit","status":"pass"}},"bom":{"rail":{"value_node":"mass_node","resolved_value":16}},"routes":{},"machine_synthesis":request});
        evaluate(&mut state,10).unwrap();
        let before=state["machine_synthesis_result"]["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]=="P01/railportal.1/load_path").unwrap()["derived"]["mass"].as_f64().unwrap();
        state["outputs"]["L"]=json!(4.0);state["outputs"]["mass_node"]=json!(16.0);state["outputs"]["unrelated"]=json!(9.0);
        apply(&mut state,11,&json!({"L":5.0})).unwrap();
        assert!(state.get("machine_synthesis_result").is_none());
        assert_eq!(state["inputs"]["L"]["unit"],"m");
        assert_eq!(state["inputs"]["L"]["source"],"user edit via worker apply");
        assert_eq!(state["inputs"]["L"]["source_history"][0],"test fixture source");
        assert!(state["outputs"].get("L").is_none()&&state["outputs"].get("mass_node").is_none());
        assert_eq!(state["outputs"]["unrelated"],9.0);
        assert_eq!(state["checks"]["load_check"]["status"],"unknown");
        assert!(state["bom"]["rail"].get("resolved_value").is_none());
        evaluate(&mut state,12).unwrap();
        let after=state["machine_synthesis_result"]["parts"].as_array().unwrap().iter().find(|p|p["part_role_id"]=="P01/railportal.1/load_path").unwrap()["derived"]["mass"].as_f64().unwrap();
        assert!((after-before*1.25).abs()<1e-8);
        assert_eq!(state["machine_synthesis_result"]["revision"],13);
    }

    #[test]
    fn synchronization_covers_quantity_and_fit_bindings() {
        let request=json!({"bindings":{"role":{"L":"length"}},"quantity_bindings":{"role":"count"},"fits":[{"bore_min":"bmin","bore_max":"bmax","shaft_min":"smin","shaft_max":"smax","gap_min":"gmin","gap_max":"gmax"}]});
        let ids=synthesis_input_ids(&request);
        assert_eq!(ids,BTreeSet::from(["length","count","bmin","bmax","smin","smax","gmin","gmax"].map(str::to_owned)));
    }
}
