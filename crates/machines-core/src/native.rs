//! Bind a revisioned beam update to a specific native document transaction.
use serde_json::{json, Map, Value};

/// Prepare, but do not execute, the existing SolidCraft engineering episode.
/// `expected_volume_mm3` must come from a caller-supplied independent reference.
pub fn prepare_beam(state:&Value, worker_rev:u64, doc:&str, doc_rev:u64, feature:u64, expected_volume_mm3:f64)->Result<Value,String>{
    prepare_box(state,worker_rev,"P01/railportal.1/load_path",doc,doc_rev,feature,expected_volume_mm3)
}

/// Prepare a checked native update for a specific compatible hollow-section role.
pub fn prepare_box(state:&Value, worker_rev:u64, role_id:&str, doc:&str, doc_rev:u64, feature:u64, expected_volume_mm3:f64)->Result<Value,String>{
    prepare_section(state,worker_rev,role_id,doc,doc_rev,feature,expected_volume_mm3,false)
}

/// Prepare a checked native update for an explicitly bound plate role.
pub fn prepare_plate(state:&Value, worker_rev:u64, role_id:&str, doc:&str, doc_rev:u64, feature:u64, expected_volume_mm3:f64)->Result<Value,String>{
    prepare_section(state,worker_rev,role_id,doc,doc_rev,feature,expected_volume_mm3,true)
}

fn prepare_section(state:&Value, worker_rev:u64, role_id:&str, doc:&str, doc_rev:u64, feature:u64, expected_volume_mm3:f64, plate:bool)->Result<Value,String>{
    if doc.is_empty() || feature==0 || !expected_volume_mm3.is_finite() || expected_volume_mm3<=0.0 {return Err("invalid native identity, feature, or expected volume".into());}
    if state.get("rev").and_then(Value::as_u64)!=Some(worker_rev){return Err("worker revision mismatch".into());}
    let result=state.get("machine_synthesis_result").ok_or("missing worker result")?;
    if result.get("revision").and_then(Value::as_u64)!=Some(worker_rev){return Err("worker result is stale".into());}
    let parts=result.get("parts").and_then(Value::as_array).ok_or("missing roles")?;
    let mut found=parts.iter().filter(|p|p.get("part_role_id").and_then(Value::as_str)==Some(role_id));
    let role=found.next().ok_or("missing beam role")?;if found.next().is_some(){return Err("duplicate beam role".into());}
    let family=if plate {"plate"} else {"box_section"};if role.get("family").and_then(Value::as_str)!=Some(family){return Err("role family does not match operation".into());}
    let checks=role.get("checks").and_then(Value::as_array).ok_or("missing checks")?;
    let required: &[&str]=if plate {&["L>0","b>0","t>0"]} else {&["L>0","b>2*t","h>2*t","t>0"]};
    for &name in required {if !checks.iter().any(|c|c.get("condition").and_then(Value::as_str)==Some(name)&&c.get("status").and_then(Value::as_str)==Some("pass")){return Err(format!("unresolved section check {name}"));}}
    let program=role.get("native_command_program").ok_or("missing native program")?;
    if program.get("source_worker_revision").and_then(Value::as_u64)!=Some(worker_rev){return Err("native program is stale".into());}
    if program.get("holes_untracked").and_then(Value::as_bool)==Some(true){return Err("hole-pattern updates are not yet tracked; refuse partial update".into());}
    let bindings=program.get("input_bindings").and_then(Value::as_object).ok_or("missing bindings")?;
    let inputs=state.get("inputs").and_then(Value::as_object).ok_or("missing inputs")?;
    let base=if role_id=="P01/railportal.1/load_path" {"P01_RailPortal".to_owned()} else {format!("MC_{}",role_id.chars().map(|c|if c.is_ascii_alphanumeric(){c}else{'_'}).collect::<String>())};
    if base.len()>58 {return Err("unsupported role identifier".into());}
    let body=if role_id=="P01/railportal.1/load_path" {"P01_RailPortal_Load_Path".to_owned()} else {format!("{base}_Body")};
    let specs:Vec<(&str,String)>=if plate {vec![("L",format!("{base}_L")),("b",format!("{base}_b")),("t",format!("{base}_t"))]} else {vec![("L",format!("{base}_L")),("b",format!("{base}_b")),("h",format!("{base}_h")),("t",format!("{base}_t"))]};
    let mut changes=Map::new();let mut lengths=[0.0;4];
    for (index,(name,param)) in specs.into_iter().enumerate(){
        let binding=bindings.get(name).ok_or_else(||format!("missing {name} binding"))?;
        if binding.get("parameter").and_then(Value::as_str)!=Some(param.as_str())||binding.get("unit").and_then(Value::as_str)!=Some("m"){return Err(format!("invalid {name} binding"));}
        let id=binding.get("input_id").and_then(Value::as_str).ok_or("missing input id")?;
        let input=inputs.get(id).ok_or("missing bound input")?;
        let value=binding.get("value").and_then(Value::as_f64).filter(|x|x.is_finite()&&*x>0.0).ok_or("invalid bound value")?;
        let source=input.get("source").and_then(Value::as_str).filter(|s|!s.trim().is_empty()).ok_or("missing input provenance")?;
        if input.get("value").and_then(Value::as_f64)!=Some(value)||input.get("unit").and_then(Value::as_str)!=Some("m")||Some(source)!=binding.get("source").and_then(Value::as_str){return Err(format!("stale {name} input"));}
        lengths[index]=value;changes.insert(param,json!(format!("{value} m")));
    }
    let (length,width,height,thickness)=if plate {(lengths[0],lengths[1],lengths[2],0.0)} else {(lengths[0],lengths[1],lengths[2],lengths[3])};
    if !plate && (width<=2.0*thickness||height<=2.0*thickness){return Err("invalid hollow section".into());}
    let mut hole_checks=Vec::new();
    if plate {
        let holes=state.get("machine_synthesis").and_then(|x|x.get("plate_holes")).and_then(|x|x.get(role_id)).and_then(Value::as_array);
        let count=holes.map_or(0,Vec::len);
        let recorded=program.get("hole_bindings").and_then(Value::as_array);
        if recorded.map_or(0,Vec::len)!=count{return Err("hole pattern count changed; rebuild topology".into());}
        hole_checks.push(json!({"kind":"parameter_length","name":format!("{base}_HC"),"equals_mm":count,"tolerance_mm":0.00001}));
        if let Some(holes)=holes.filter(|h|!h.is_empty()) {
            if holes.len()>14{return Err("tracked hole limit exceeds native transaction check capacity".into());}
            let recorded=program.get("hole_bindings").and_then(Value::as_array).ok_or("missing hole bindings")?;
            if recorded.len()!=holes.len(){return Err("hole pattern count changed; rebuild topology".into());}
            for (i,(hole,record)) in holes.iter().zip(recorded).enumerate() {
                let mut row=[0.0;3];
                for (j,(key,axis)) in [("x","X"),("y","Y"),("r","R")].into_iter().enumerate() {
                    let id=hole.get(key).and_then(Value::as_str).ok_or("hole input must be explicitly bound")?;
                    let bound=record.get(key).ok_or("missing hole binding")?;let source=inputs.get(id).ok_or("missing hole input")?;
                    let value=source.get("value").and_then(Value::as_f64).filter(|v|v.is_finite()).ok_or("invalid hole input")?;
                    if (key=="r"&&value<=0.0)||source.get("unit").and_then(Value::as_str)!=Some("m")||source.get("source").and_then(Value::as_str).filter(|v|!v.trim().is_empty()).is_none()||bound.get("input_id").and_then(Value::as_str)!=Some(id)||bound.get("value").and_then(Value::as_f64)!=Some(value)||bound.get("source")!=source.get("source") {return Err("stale or invalid hole binding".into());}
                    row[j]=value;changes.insert(format!("{base}_H{i:02}_{axis}"),json!(format!("{value} m")));
                }
                hole_checks.push(json!({"kind":"cylinder_axis","feature_id":feature,"body_name":body,"center_xy_mm":[row[0]*1000.0,row[1]*1000.0],"radius_mm":row[2]*1000.0,"z_mm":[0.0,height*1000.0],"tolerance_mm":0.00001}));
                hole_checks.push(json!({"kind":"cylinder_clear","feature_id":feature,"body_name":body,"center_xy_mm":[row[0]*1000.0,row[1]*1000.0],"radius_mm":row[2]*1000.0,"z_mm":[0.0,height*1000.0]}));
            }
        }
    }
    let max_mm=if plate {[length*1000.0,width*1000.0,height*1000.0]} else {[width*1000.0,height*1000.0,length*1000.0]};
    let mut requirements=vec![json!({"kind":"body_volume","feature_id":feature,"body_name":body,"equals_mm3":expected_volume_mm3,"tolerance_mm3":0.1}),json!({"kind":"body_bounds","feature_id":feature,"body_name":body,"min_mm":[0,0,0],"max_mm":max_mm,"tolerance_mm":0.00001})];requirements.extend(hole_checks);
    Ok(json!({"document":doc,"revision":doc_rev,"commands":[{"command":"parameters.change","params":{"changes":changes}}],"requirements":requirements}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> Value {
        let mut inputs=Map::new();let mut bindings=Map::new();
        for (id,param,value) in [("L","P01_RailPortal_L",5.0),("b","P01_RailPortal_b",0.6),("h","P01_RailPortal_h",0.7),("t","P01_RailPortal_t",0.025)] {
            inputs.insert(id.into(),json!({"value":value,"unit":"m","source":"fixture"}));
            bindings.insert(id.into(),json!({"parameter":param,"input_id":id,"value":value,"unit":"m","source":"fixture"}));
        }
        json!({"rev":3,"inputs":inputs,"machine_synthesis_result":{"revision":3,"parts":[{"part_role_id":"P01/railportal.1/load_path","family":"box_section","checks":[{"condition":"L>0","status":"pass"},{"condition":"b>2*t","status":"pass"},{"condition":"h>2*t","status":"pass"},{"condition":"t>0","status":"pass"}],"native_command_program":{"source_worker_revision":3,"input_bindings":bindings}}]}})
    }
    #[test]
    fn prepares_revision_bound_single_command(){
        let result=prepare_beam(&state(),3,"doc",7,2,312_500_000.0).unwrap();
        assert_eq!(result["document"],"doc");assert_eq!(result["revision"],7);
        assert_eq!(result["commands"].as_array().unwrap().len(),1);
        assert_eq!(result["commands"][0]["params"]["changes"]["P01_RailPortal_L"],"5 m");
        assert_eq!(result["requirements"][1]["max_mm"],json!([600.0,700.0,5000.0]));
    }
    #[test]
    fn prepares_cross_machine_role_and_rejects_foreign_bindings(){
        let mut v=state();let role=&mut v["machine_synthesis_result"]["parts"][0];role["part_role_id"]=json!("P02/base.1/load_path");
        for name in ["L","b","h","t"] {role["native_command_program"]["input_bindings"][name]["parameter"]=json!(format!("MC_P02_base_1_load_path_{name}"));}
        let out=prepare_box(&v,3,"P02/base.1/load_path","doc",7,2,312_500_000.0).unwrap();
        assert_eq!(out["requirements"][0]["body_name"],"MC_P02_base_1_load_path_Body");
        assert_eq!(out["commands"][0]["params"]["changes"]["MC_P02_base_1_load_path_b"],"0.6 m");
        v["machine_synthesis_result"]["parts"][0]["native_command_program"]["input_bindings"]["b"]["parameter"]=json!("foreign");
        assert!(prepare_box(&v,3,"P02/base.1/load_path","doc",7,2,1.0).is_err());
    }
    #[test]
    fn plate_role_prepares_and_rejects_wrong_family(){
        let mut v=state();let role=&mut v["machine_synthesis_result"]["parts"][0];role["part_role_id"]=json!("P01/datum.1/support");role["family"]=json!("plate");role["checks"]=json!([{"condition":"L>0","status":"pass"},{"condition":"b>0","status":"pass"},{"condition":"t>0","status":"pass"}]);
        for name in ["L","b","t"] {role["native_command_program"]["input_bindings"][name]["parameter"]=json!(format!("MC_P01_datum_1_support_{name}"));}
        let out=prepare_plate(&v,3,"P01/datum.1/support","doc",7,2,30000000.0).unwrap();
        assert_eq!(out["requirements"][0]["body_name"],"MC_P01_datum_1_support_Body");assert_eq!(out["requirements"][1]["max_mm"],json!([5000.0,600.0,25.0]));
        assert!(prepare_box(&v,3,"P01/datum.1/support","doc",7,2,1.0).is_err());
    }
    #[test]
    fn tracked_hole_checks_bind_revision_inputs_and_reject_removed_holes() {
        let mut v=state();let role=&mut v["machine_synthesis_result"]["parts"][0];role["part_role_id"]=json!("P01/datum.1/support");role["family"]=json!("plate");role["checks"]=json!([{"condition":"L>0","status":"pass"},{"condition":"b>0","status":"pass"},{"condition":"t>0","status":"pass"}]);
        for name in ["L","b","t"] {role["native_command_program"]["input_bindings"][name]["parameter"]=json!(format!("MC_P01_datum_1_support_{name}"));}
        role["native_command_program"]["hole_bindings"]=json!([{"x":{"input_id":"x","value":0.02,"source":"fixture"},"y":{"input_id":"y","value":0.03,"source":"fixture"},"r":{"input_id":"r","value":0.005,"source":"fixture"}}]);
        v["machine_synthesis"]=json!({"plate_holes":{"P01/datum.1/support":[{"x":"x","y":"y","r":"r"}]}});
        for (name,value) in [("x",0.02),("y",0.03),("r",0.005)] {v["inputs"][name]=json!({"value":value,"unit":"m","source":"fixture"});}
        let out=prepare_plate(&v,3,"P01/datum.1/support","doc",7,2,1.0).unwrap();assert_eq!(out["requirements"].as_array().unwrap().len(),5);assert_eq!(out["commands"][0]["params"]["changes"]["MC_P01_datum_1_support_H00_R"],"0.005 m");
        let mut changed=v.clone();changed["inputs"]["r"]["value"]=json!(0.006);assert!(prepare_plate(&changed,3,"P01/datum.1/support","doc",7,2,1.0).is_err());
        v["machine_synthesis"]["plate_holes"]["P01/datum.1/support"]=json!([]);assert!(prepare_plate(&v,3,"P01/datum.1/support","doc",7,2,1.0).is_err());
    }
    #[test]
    fn refuses_stale_missing_or_unsafe_inputs(){
        let mut v=state();assert!(prepare_beam(&v,4,"doc",7,2,1.0).is_err());
        v["inputs"]["b"]["value"]=json!(0.61);assert!(prepare_beam(&v,3,"doc",7,2,1.0).is_err());
        let mut v=state();v["machine_synthesis_result"]["parts"][0]["checks"][1]["status"]=json!("fail");assert!(prepare_beam(&v,3,"doc",7,2,1.0).is_err());
        assert!(prepare_beam(&state(),3,"doc",7,2,f64::NAN).is_err());
    }
}
