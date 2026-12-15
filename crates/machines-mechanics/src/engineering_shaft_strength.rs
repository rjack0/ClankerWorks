//! Conditional elastic strength screen for a circular concentric shaft.
//! Uniform material, static load, no stress concentration, axial stress, fatigue,
//! bearing load distribution, plasticity, or physical material verification.
//! All quantities are SI. Caller supplies bending moment at the critical section.

#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub bending_moment_nm: f64,
    pub torque_nm: f64,
    pub outer_diameter_m: f64,
    pub inner_diameter_m: f64,
    pub yield_strength_pa: f64,
    pub required_safety_factor: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct ResultScreen {
    pub bending_stress_pa: f64,
    pub torsional_shear_pa: f64,
    pub von_mises_pa: f64,
    pub allowable_von_mises_pa: f64,
    pub passes: bool,
}

pub fn screen(v: Input) -> Result<ResultScreen, &'static str> {
    let d=v.outer_diameter_m; let inner=v.inner_diameter_m;
    if !v.bending_moment_nm.is_finite() || v.bending_moment_nm.abs()>1e12
        || !v.torque_nm.is_finite() || v.torque_nm.abs()>1e12
        || !(1e-6..=100.0).contains(&d) || !inner.is_finite() || inner<0.0 || inner/d>0.95
        || !(1.0..=1e13).contains(&v.yield_strength_pa)
        || !(1.0..=1e6).contains(&v.required_safety_factor) {
        return Err("outside declared numerical domain");
    }
    let annulus=1.0-(inner/d).powi(4);
    let section=std::f64::consts::PI*d.powi(3)*annulus;
    let bending=32.0*v.bending_moment_nm.abs()/section;
    let shear=16.0*v.torque_nm.abs()/section;
    let equivalent=bending.hypot(3.0_f64.sqrt()*shear);
    let allowable=v.yield_strength_pa/v.required_safety_factor;
    if !section.is_normal() || !bending.is_finite() || !shear.is_finite() || !equivalent.is_finite() || !allowable.is_normal() {
        return Err("invalid computed strength result");
    }
    Ok(ResultScreen {bending_stress_pa:bending,torsional_shear_pa:shear,von_mises_pa:equivalent,
        allowable_von_mises_pa:allowable,passes:equivalent<=allowable})
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample()->Input { Input {bending_moment_nm:100.,torque_nm:50.,outer_diameter_m:0.04,inner_diameter_m:0.,yield_strength_pa:250e6,required_safety_factor:2.} }
    #[test] fn closed_form_combined_and_limits() {
        let v=sample(); let r=screen(v).unwrap(); let den=std::f64::consts::PI*0.04_f64.powi(3);
        let b=3200./den;let t=800./den;
        assert!((r.bending_stress_pa/b-1.).abs()<1e-12);
        assert!((r.torsional_shear_pa/t-1.).abs()<1e-12);
        assert!((r.von_mises_pa/(b*b+3.*t*t).sqrt()-1.).abs()<1e-12);
        assert!(r.passes);assert!(!screen(Input{yield_strength_pa:r.von_mises_pa,..v}).unwrap().passes);
    }
    #[test] fn hollow_and_signed_loading() {
        let v=sample();let solid=screen(v).unwrap();let hollow=screen(Input{inner_diameter_m:0.03,..v}).unwrap();
        assert!(hollow.von_mises_pa>solid.von_mises_pa);
        assert_eq!(solid.von_mises_pa,screen(Input{bending_moment_nm:-v.bending_moment_nm,torque_nm:-v.torque_nm,..v}).unwrap().von_mises_pa);
    }
    #[test] fn rejects_invalid_and_handles_unloaded() {
        let v=sample();
        for bad in [Input{inner_diameter_m:0.04,..v},Input{yield_strength_pa:0.,..v},Input{torque_nm:f64::NAN,..v},Input{required_safety_factor:0.5,..v}] {assert!(screen(bad).is_err());}
        assert_eq!(screen(Input{bending_moment_nm:0.,torque_nm:0.,..v}).unwrap().von_mises_pa,0.);
    }
}
