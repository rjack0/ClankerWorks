//! SolidCraft command-script sequencing: the same step and failure semantics as Session.
#![forbid(unsafe_code)]
use serde_json::Value;

/// A script is an array or an object with a `commands` array; it has at most 100,000 steps.
pub fn script_steps(script: &Value) -> Result<&Vec<Value>, &'static str> {
    let list = match script {
        Value::Array(a) => a,
        Value::Object(o) => o.get("commands").and_then(Value::as_array).ok_or("script: missing `commands` array")?,
        _ => return Err("script must be a JSON array or {\"commands\": [...]}"),
    };
    if list.len() > 100_000 { return Err("script too long"); }
    Ok(list)
}

/// Failure keeps the successful prefix; `error == None` means no string command was supplied.
#[derive(Debug)]
pub struct StepFailure<E> { pub index: usize, pub command: Option<String>, pub error: Option<E> }
#[derive(Debug)]
pub struct ScriptRun<E> { pub results: Vec<Value>, pub failure: Option<StepFailure<E>> }

/// Execute in order, stop at first error, and notify only successful steps.
/// Engine owns command resolution, undo semantics, timings, and mutation.
pub fn run_steps<E>(list: &[Value], mut execute: impl FnMut(usize,&str,&Value)->Result<Value,E>, mut each: impl FnMut(usize,&Value)) -> ScriptRun<E> {
    let mut results=Vec::new();
    for (index,step) in list.iter().enumerate() {
        let Some(id)=step.get("command").or_else(||step.get("id")).and_then(Value::as_str) else {
            return ScriptRun{results,failure:Some(StepFailure{index,command:None,error:None})};
        };
        let params=step.get("params").cloned().unwrap_or(Value::Null);
        match execute(index,id,&params) {
            Ok(result)=>{each(index,&result);results.push(result)},
            Err(error)=>return ScriptRun{results,failure:Some(StepFailure{index,command:Some(id.to_owned()),error:Some(error)})},
        }
    }
    ScriptRun{results,failure:None}
}

#[cfg(test)]
mod tests {
    use super::*;use serde_json::json;
    #[test]fn supports_both_script_shapes_and_rejects_bad_or_oversized(){
        assert_eq!(script_steps(&json!([{"command":"a"}])).unwrap().len(),1);
        assert_eq!(script_steps(&json!({"commands":[]})).unwrap().len(),0);
        assert!(script_steps(&json!({})).is_err());assert!(script_steps(&json!(null)).is_err());
        assert!(script_steps(&Value::Array(vec![Value::Null;100_001])).is_err());
    }
    #[test]fn keeps_success_prefix_and_notifies_in_order(){
        let mut seen=Vec::new();let mut called=Vec::new();let list=json!([{"id":"first"},{"command":"bad","params":{"v":2}},{"command":"never"}]);
        let out=run_steps(script_steps(&list).unwrap(),|_,id,p|{called.push((id.to_string(),p.clone()));if id=="bad"{Err("failed")}else{Ok(json!(42))}},|i,_|seen.push(i));
        assert_eq!(seen,vec![0]);assert_eq!(called.len(),2);assert_eq!(called[0].1,Value::Null);assert_eq!(out.results,vec![json!(42)]);
        let fail=out.failure.unwrap();assert_eq!(fail.index,1);assert_eq!(fail.command.as_deref(),Some("bad"));assert_eq!(fail.error,Some("failed"));
    }
    #[test]fn missing_command_stops_without_execution(){
        let list=json!([{"command":"ok"},{"id":4},{"command":"never"}]);let mut calls=0;
        let out=run_steps(script_steps(&list).unwrap(),|_,_,_|{calls+=1;Ok::<_,()>(json!(true))},|_,_|{});
        assert_eq!(calls,1);assert_eq!(out.failure.unwrap().index,1);
    }
}
