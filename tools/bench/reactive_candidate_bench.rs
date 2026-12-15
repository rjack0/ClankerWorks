//! Standalone timing of the actual engineering graph module; excludes CAD and inference.
#![allow(dead_code)]
#[path = "../../crates/engine/src/engineering_graph.rs"]
mod engineering_graph;
use engineering_graph::{Check, Graph, Operation, Quantity, Unit};
use std::time::Instant;

fn main() {
    let input = |x,u| Operation::Input(Quantity::new(x,u));
    let graph=Graph::new(vec![
        ("load".into(),input(1000.0,Unit::Newton)), ("span".into(),input(0.07,Unit::Metre)),
        ("modulus".into(),input(210e9,Unit::Pascal)), ("limit".into(),input(5e-6,Unit::Metre)),
        ("ratio".into(),input(0.0,Unit::Ratio)),
        ("diameter".into(),Operation::SupportedShaftDiameter {load:"load".into(),length:"span".into(),modulus:"modulus".into(),deflection:"limit".into(),bore_ratio:"ratio".into()})
    ],vec!["diameter".into()]).unwrap();
    let mut durations=Vec::new(); let mut max_error=0.0_f64; let mut checksum=0.0_f64;
    for _ in 0..20 {
        let start=Instant::now();
        for i in 0..10_000 {
            let load=1000.0 + f64::from(i)*0.3;
            let candidate=graph.prepare(0,"load",Quantity::new(load,Unit::Newton)).unwrap();
            assert_eq!(candidate.receipt().shaft_deflection_check,Check::Pass);
            let got=candidate.graph().get("diameter").unwrap().value;
            let expected=(4.0*load*0.07_f64.powi(3)/(3.0*std::f64::consts::PI*210e9*5e-6)).sqrt().sqrt();
            let error=(got-expected).abs();max_error=max_error.max(error);assert!(error<1e-12);
            checksum+=std::hint::black_box(got);
        }
        durations.push(start.elapsed().as_secs_f64()*1000.0);
    }
    durations.sort_by(f64::total_cmp);
    println!("{{\"samples\":20,\"candidates_per_sample\":10000,\"p50_ms\":{},\"p95_ms\":{},\"max_ms\":{},\"max_abs_error_m\":{},\"checksum\":{},\"sorted_samples_ms\":{:?},\"scope\":\"standalone optimized actual Rust graph source; independent formula checked for every candidate; excludes CAD, inference and physical validation\"}}",(durations[9]+durations[10])/2.0,durations[18],durations[19],max_error,checksum,durations);
}
