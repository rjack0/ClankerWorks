//! Preliminary torsion screening for a circular, concentric hollow shaft.
//! SI inputs and outputs. Uniform elastic torque and constant cross section only.
//! No stress concentration, bending, fatigue, buckling, keys, plasticity or physical testing.

#[derive(Clone, Copy, Debug)]
pub struct TorsionInput {
    pub torque_nm: f64,
    pub length_m: f64,
    pub outer_diameter_m: f64,
    pub inner_diameter_m: f64,
    pub shear_modulus_pa: f64,
    pub allowable_shear_pa: f64,
    pub max_twist_rad: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct TorsionResult {
    pub polar_second_moment_m4: f64,
    pub maximum_shear_pa: f64,
    pub twist_rad: f64,
    pub stress_within_limit: bool,
    pub twist_within_limit: bool,
}

/// Calculate a screening result only after checking a conservative numerical domain.
/// Passing results are conditional on the stated ideal model and supplied limits.
pub fn screen(input: TorsionInput) -> Result<TorsionResult, &'static str> {
    let TorsionInput { torque_nm, length_m, outer_diameter_m: d, inner_diameter_m: inner, shear_modulus_pa, allowable_shear_pa, max_twist_rad } =
        input;
    if !torque_nm.is_finite()
        || torque_nm.abs() > 1e9
        || !(1e-4..=100.0).contains(&length_m)
        || !(1e-6..=100.0).contains(&d)
        || !inner.is_finite()
        || inner < 0.0
        || inner / d > 0.95
        || !(1e6..=1e13).contains(&shear_modulus_pa)
        || !(1.0..=1e13).contains(&allowable_shear_pa)
        || !(1e-12..=100.0).contains(&max_twist_rad)
    {
        return Err("outside declared numerical domain");
    }
    let ratio = inner / d;
    let j = std::f64::consts::PI * d.powi(4) * (1.0 - ratio.powi(4)) / 32.0;
    let stress = torque_nm.abs() * d / (2.0 * j);
    let twist = torque_nm.abs() * length_m / (shear_modulus_pa * j);
    if !j.is_normal() || j <= 0.0 || !stress.is_finite() || !twist.is_finite() || (torque_nm != 0.0 && (stress == 0.0 || twist == 0.0)) {
        return Err("invalid calculated result");
    }
    Ok(TorsionResult {
        polar_second_moment_m4: j,
        maximum_shear_pa: stress,
        twist_rad: twist,
        stress_within_limit: stress <= allowable_shear_pa,
        twist_within_limit: twist <= max_twist_rad,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> TorsionInput {
        TorsionInput {
            torque_nm: 100.0,
            length_m: 1.0,
            outer_diameter_m: 0.1,
            inner_diameter_m: 0.0,
            shear_modulus_pa: 80e9,
            allowable_shear_pa: 10e6,
            max_twist_rad: 0.01,
        }
    }
    #[test]
    fn solid_shaft_known_closed_form_and_sign_symmetry() {
        let a = screen(sample()).unwrap();
        let expected_stress = 16.0 * 100.0 / (std::f64::consts::PI * 0.1_f64.powi(3));
        let expected_twist = 32.0 * 100.0 / (std::f64::consts::PI * 80e9 * 0.1_f64.powi(4));
        assert!((a.maximum_shear_pa / expected_stress - 1.0).abs() < 1e-12);
        assert!((a.twist_rad / expected_twist - 1.0).abs() < 1e-12);
        assert_eq!(a.maximum_shear_pa, screen(TorsionInput { torque_nm: -100.0, ..sample() }).unwrap().maximum_shear_pa);
    }
    #[test]
    fn hollow_section_increases_stress_and_twist_and_limits_fail() {
        let solid = screen(sample()).unwrap();
        let hollow = screen(TorsionInput { inner_diameter_m: 0.09, allowable_shear_pa: 100.0, max_twist_rad: 1e-9, ..sample() }).unwrap();
        assert!(hollow.maximum_shear_pa > solid.maximum_shear_pa && hollow.twist_rad > solid.twist_rad);
        assert!(!hollow.stress_within_limit && !hollow.twist_within_limit);
    }
    #[test]
    fn rejects_invalid_and_nonfinite_domains() {
        for input in [
            TorsionInput { inner_diameter_m: 0.1, ..sample() },
            TorsionInput { shear_modulus_pa: 0.0, ..sample() },
            TorsionInput { torque_nm: f64::NAN, ..sample() },
            TorsionInput { max_twist_rad: f64::INFINITY, ..sample() },
        ] {
            assert!(screen(input).is_err());
        }
        let unloaded = screen(TorsionInput { torque_nm: 0.0, ..sample() }).unwrap();
        assert_eq!(unloaded.maximum_shear_pa, 0.0);
        assert_eq!(unloaded.twist_rad, 0.0);
    }
}
