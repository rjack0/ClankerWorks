//! Native SolidCraft script sequencing, generic over an executor, using only `std`.
use crate::json::Value;

/// Match SolidCraft Session's accepted top-level JSON forms and 100,000-step limit.
pub fn script_steps(script:&Value)->Result<&Vec<Value>, &'static str>{
    let list=match script{Value::Array(list)=>list,Value::Object(o)=>o.get("commands").and_then(Value::as_array).ok_or("script: missing `commands` array")?,_=>return Err("script must be a JSON array or {\"commands\": [...]}")};
    if list.len()>100_000{return Err("script too long")};Ok(list)
}
#[derive(Debug)]pub struct StepFailure<E>{pub index:usize,pub command:Option<String>,pub error:Option<E>}
#[derive(Debug)]pub struct ScriptRun<E>{pub results:Vec<Value>,pub failure:Option<StepFailure<E>>}
/// Execute in source order; stop at the first bad or failing command and retain successful results.
pub fn run_steps<E>(list:&[Value],mut execute:impl FnMut(usize,&str,&Value)->Result<Value,E>,mut each:impl FnMut(usize,&Value))->ScriptRun<E>{
    let mut results=Vec::new();
    for(index,step)in list.iter().enumerate(){
        let Some(id)=step.get("command").or_else(||step.get("id")).and_then(Value::as_str)else{return ScriptRun{results,failure:Some(StepFailure{index,command:None,error:None})}};
        let null=Value::Null;let params=step.get("params").unwrap_or(&null);
        match execute(index,id,params){Ok(value)=>{each(index,&value);results.push(value)},Err(error)=>return ScriptRun{results,failure:Some(StepFailure{index,command:Some(id.to_owned()),error:Some(error)})}}
    }ScriptRun{results,failure:None}
}
#[cfg(test)]mod tests{use super::*;use crate::json::from_slice;
#[test]fn prefix_is_preserved_and_failure_stops(){let input=from_slice(br#"[{"id":"first"},{"command":"bad"},{"command":"never"}]"#).unwrap();let mut seen=Vec::new();let run=run_steps(script_steps(&input).unwrap(),|_,id,p|if id=="bad"{Err("bad")}else{assert_eq!(*p,Value::Null);Ok(Value::Bool(true))},|i,_|seen.push(i));assert_eq!(seen,[0]);assert_eq!(run.results.len(),1);assert_eq!(run.failure.unwrap().index,1)}
}
