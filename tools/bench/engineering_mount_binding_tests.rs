#![allow(dead_code)]
mod engineering_episode {
    #[derive(Clone, Debug)]
    pub enum Requirement {
        BodyBounds { feature_id: u64, body_name: String, min_mm: [f64; 3], max_mm: [f64; 3], tolerance_mm: f64 },
        BodyVolume { feature_id: u64, body_name: String, equals_mm3: f64, tolerance_mm3: f64 },
        CylinderClear { feature_id:u64, body_name:String, center_xy_mm:[f64;2], radius_mm:f64, z_mm:[f64;2] },
        CylinderAxis { feature_id: u64, body_name: String, center_xy_mm: [f64; 2], radius_mm: f64, z_mm: [f64; 2], tolerance_mm: f64 },
        ComponentCylinderAxis { component_id:u64, center_xy_mm:[f64;2], radius_mm:f64, z_mm:[f64;2], tolerance_mm:f64 },
    }
}
#[path = "../../crates/engine/src/engineering_graph.rs"]
mod engineering_graph;
#[path = "../../crates/engine/src/engineering_graph_binding.rs"]
mod engineering_graph_binding;

#[path = "../../crates/engine/src/engineering_torsion.rs"]
mod engineering_torsion;

#[path = "../../crates/engine/src/engineering_bearing.rs"]
mod engineering_bearing;

#[path = "../../crates/engine/src/engineering_fit.rs"]
mod engineering_fit;

#[test]
fn growing_shaft_refuses_mount_bolt_collision_before_any_cad_commit() {
    use engineering_graph::{Graph, Operation, Quantity, Unit};
    use engineering_graph_binding::{ShaftBinding, MountingBinding, MountHole, prepare_shaft_checks};
    let input=|v,u| Operation::Input(Quantity::new(v,u));
    let graph=Graph::new(vec![
        ("load".into(),input(2000.0,Unit::Newton)), ("length".into(),input(0.15,Unit::Metre)),
        ("span".into(),input(0.07,Unit::Metre)), ("e".into(),input(210e9,Unit::Pascal)),
        ("limit".into(),input(0.000005,Unit::Metre)), ("ratio".into(),input(0.0,Unit::Ratio)),
        ("diameter".into(),Operation::SupportedShaftDiameter {load:"load".into(),length:"span".into(),modulus:"e".into(),deflection:"limit".into(),bore_ratio:"ratio".into()}),
        ("bore".into(),Operation::MultiplyRatio {source:"diameter".into(),ratio:"ratio".into()})],vec!["diameter".into()]).unwrap();
    let binding=ShaftBinding { diameter_node:"diameter".into(),bore_node:"bore".into(),bore_ratio_node:"ratio".into(),
        length_node:"length".into(),analysis_span_node:Some("span".into()),feature_id:1,body_name:"Shaft".into(),origin_mm:[0.;3],
        bounds_tolerance_mm:0.0001,volume_tolerance_mm3:0.0001,envelopes:vec![],torsion:None,supports:None,bearing_life:None,gear:None,
        strength:None,mounting:Some(MountingBinding {feature_id:2,body_name:"Mount".into(),corner_xy_mm:[-50.,-30.],length_mm:100.,width_mm:60.,z_offset_mm:4.,thickness_mm:6.,clearance_offset_mm:8.1,
            holes:vec![MountHole{center_xy_mm:[25.,0.],radius_mm:3.}],tolerance_mm:0.0001,volume_tolerance_mm3:0.0001})};
    let low=graph.prepare(0,"load",Quantity::new(2000.,Unit::Newton)).unwrap();
    let high=graph.prepare(0,"load",Quantity::new(8000.,Unit::Newton)).unwrap();
    assert!(prepare_shaft_checks(&low,&binding).is_ok());
    assert_eq!(prepare_shaft_checks(&high,&binding).unwrap_err(),"mounting hole is invalid or intersects clearance");
}

#[path = "../../crates/engine/src/engineering_shaft_strength.rs"]
mod engineering_shaft_strength;
