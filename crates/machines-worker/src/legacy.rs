use solidcraft_machines_worker::{CapabilityGraph, Supply};
use std::io::{self, BufRead};

pub fn run() -> Result<(), String> {
    let mut nodes = Vec::new();
    let mut target = None;
    for line in io::stdin().lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let mut fields = line.split('\t');
        let kind = fields.next().unwrap_or("");
        let id = fields.next().ok_or("missing identifier")?;
        match kind {
            "target" => target = Some(id.to_owned()),
            "available" => nodes.push((id.to_owned(), Supply::Available)),
            "purchased" => nodes.push((id.to_owned(), Supply::Purchased)),
            "unknown" => nodes.push((id.to_owned(), Supply::Unknown)),
            "make" => {
                let dependencies = fields.next().ok_or("missing dependencies")?;
                nodes.push((id.to_owned(), Supply::Make(dependencies.split(',').map(str::to_owned).collect())));
            }
            _ => return Err("unknown record type".into()),
        }
    }
    let target = target.ok_or("missing target")?;
    let result = CapabilityGraph::new(nodes)?.assess(&target);
    println!("target\t{target}");
    println!("ready_with_purchases\t{}", result.declared_ready_with_purchases);
    println!("internal_closure\t{}", result.declared_internal_closure);
    println!("missing_count\t{}", result.missing.len());
    println!("missing\t{}", result.missing.into_iter().collect::<Vec<_>>().join(","));
    println!("purchased\t{}", result.purchased.into_iter().collect::<Vec<_>>().join(","));
    println!("cycles\t{}", result.cycles.len());
    Ok(())
}
