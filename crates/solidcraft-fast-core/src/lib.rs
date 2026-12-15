#![forbid(unsafe_code)]
extern crate self as solidcore_numerics;
#[path="../../../solidcore/crates/solidcore-numerics/src/lib.rs"] pub mod numerics;
pub use numerics::*;
#[path="../../../solidcore/crates/cad-planar/src/lib.rs"] pub mod geometry;
pub use geometry::{det,exact,planar,vector,affine,cylinder,mass,Refused};
#[path="../../../solidcore/crates/solidcore-topology-base/src/lib.rs"] pub mod topology;
pub use topology::{ids,EntityRef};
#[path="../../machines-doc/src/lib.rs"] pub mod document;
pub use document::*;
#[path="../../machines-mechanics/src/lib.rs"] pub mod mechanics;

/// Standard-library JSON and command-script sequencing.
pub mod json;
pub mod script;

extern crate self as cad_values;
extern crate self as cad_planar;
#[path="../../../solidcore/crates/cad-values/src/lib.rs"] pub mod neutral_values;
pub use neutral_values::{vec,Vec2,Vec3,Plane,Seg2,Loop2,Region2,CurveAccuracy,MAX_BEZIER_CTRL,MAX_BEZIER_DEGREE};
#[path="../../../solidcore/crates/cad-profile/src/lib.rs"] pub mod profile_core;
pub use profile_core::{aabb2,profile,ring,sketch,values,vec_geom,plane_geom,Aabb2,Aabb3,UnitVec3,prelude};

/// JSON wire conversion for SolidCore curves and planar regions.
pub mod profile_json;

/// Portable SolidCore B-rep records and structural validation.
#[path="../../../solidcore/crates/solidcore-brep-record/src/lib.rs"] pub mod brep_record;

#[cfg(test)]
mod fast_integration_tests {
    use super::*;
    #[test]
    fn brep_record_checks_structure_in_std_core() {
        let b=brep_record::brep::Brep{version:0,tolerance:0.01,regions:vec![],shells:vec![],faces:vec![],edges:vec![],vertices:vec![]};
        assert!(b.validate().is_err());
    }
    #[test]
    fn profile_json_round_trips_original_curve_types() {
        let curves=[Seg2::Line{a:Vec2::new(0.,0.),b:Vec2::new(1.,0.)},Seg2::Arc{center:Vec2::new(0.,0.),radius:2.,start:0.,sweep:1.},Seg2::Cubic{p0:Vec2::new(0.,0.),p1:Vec2::new(1.,0.),p2:Vec2::new(1.,1.),p3:Vec2::new(0.,1.)},Seg2::Conic{a:Vec2::new(0.,0.),apex:Vec2::new(1.,1.),b:Vec2::new(2.,0.),w:0.5},Seg2::Bezier{n:4,p:[Vec2::ZERO;MAX_BEZIER_CTRL]}];
        for c in curves {assert_eq!(profile_json::segment_from_json(&profile_json::segment_to_json(&c)).unwrap(),c)}
    }
}

extern crate self as cad_geom;
/// SolidCraft's original dimension-aware expression evaluator.
#[path="../../doc/src/expr.rs"] pub mod expr;
#[derive(Clone,Debug,PartialEq)]
pub enum DocError { Expr(String) }
impl std::fmt::Display for DocError { fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result { match self { Self::Expr(s)=>write!(f,"{s}") } } }
impl std::error::Error for DocError {}

#[cfg(test)]
mod expression_integration_tests {
    use super::expr::{eval_params,ParamDef};
    #[test]
    fn evaluates_units_dependencies_and_reports_cycles() {
        let params=[ParamDef{name:"width".into(),expr:"2 in".into(),unit:"mm".into()},ParamDef{name:"length".into(),expr:"width * 3 + 5 mm".into(),unit:"mm".into()},ParamDef{name:"a".into(),expr:"b + 1 mm".into(),unit:"mm".into()},ParamDef{name:"b".into(),expr:"a + 1 mm".into(),unit:"mm".into()}];
        let (values,errors)=eval_params(&params,1.0);assert!((values["width"].v-50.8).abs()<1e-10);assert!((values["length"].v-157.4).abs()<1e-10);assert_eq!(values["length"].len,1);assert!(errors["a"].contains("circular"));assert!(errors["b"].contains("circular"));
    }
}

/// Original SolidCraft sketch solver linear algebra.
#[path="../../sketch/src/linalg.rs"] pub mod sketch_linalg;

/// Original SolidCore constraint residuals and automatic derivatives.
#[path="../../../solidcore/crates/cad-geom/src/constraint.rs"] pub mod constraint;
