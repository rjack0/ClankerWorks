//! Basic rolling-bearing L10 fatigue-life screening for supplied equivalent dynamic load.
//! Reference: SKF Rolling Bearings catalogue, basic rating life, https://www.skf.com/binaries/pub12/Images/0901d196802809de-Rolling-bearings---17000_1-EN_tcm_12-121486.pdf#page=91
//! Caller supplies C and equivalent P from appropriate manufacturer data; no catalog selection,
//! static rating, preload, contamination, lubrication, temperature or actual service life is inferred.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BearingKind {
    Ball,
    Roller,
}
#[derive(Clone, Copy, Debug)]
pub struct BearingInput {
    pub kind: BearingKind,
    pub dynamic_rating_n: f64,
    pub equivalent_dynamic_load_n: f64,
    pub speed_rpm: f64,
    pub required_life_hours: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct BearingResult {
    pub basic_life_million_revolutions: f64,
    pub basic_life_hours: f64,
    pub meets_supplied_life_requirement: bool,
}
/// Returns a conditional calculation; a pass is not evidence of fitness or actual service life.
pub fn screen(input: BearingInput) -> Result<BearingResult, &'static str> {
    let BearingInput { kind, dynamic_rating_n: c, equivalent_dynamic_load_n: p, speed_rpm: n, required_life_hours: required } = input;
    if !(1e-3..=1e10).contains(&c) || !(1e-3..=1e10).contains(&p) || !(1e-3..=1e7).contains(&n) || !(1e-6..=1e10).contains(&required) {
        return Err("outside declared numerical domain");
    }
    let exponent = match kind {
        BearingKind::Ball => 3.0,
        BearingKind::Roller => 10.0 / 3.0,
    };
    let million_revolutions = (c / p).powf(exponent);
    let hours = million_revolutions * 1e6 / (60.0 * n);
    if !million_revolutions.is_normal() || !hours.is_normal() || million_revolutions <= 0.0 || hours <= 0.0 {
        return Err("invalid computed bearing life");
    }
    Ok(BearingResult {
        basic_life_million_revolutions: million_revolutions,
        basic_life_hours: hours,
        meets_supplied_life_requirement: hours >= required,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> BearingInput {
        BearingInput {
            kind: BearingKind::Ball,
            dynamic_rating_n: 10_000.0,
            equivalent_dynamic_load_n: 2_000.0,
            speed_rpm: 1_000.0,
            required_life_hours: 2_000.0,
        }
    }
    #[test]
    fn ball_reference_case_and_hours() {
        let r = screen(input()).unwrap();
        assert!((r.basic_life_million_revolutions - 125.0).abs() < 1e-10);
        assert!((r.basic_life_hours - 125_000_000.0 / 60_000.0).abs() < 1e-10);
        assert!(r.meets_supplied_life_requirement);
    }
    #[test]
    fn roller_exponent_and_requirement_failure() {
        let r = screen(BearingInput { kind: BearingKind::Roller, required_life_hours: 1e9, ..input() }).unwrap();
        assert!((r.basic_life_million_revolutions - 5.0_f64.powf(10.0 / 3.0)).abs() < 1e-10);
        assert!(!r.meets_supplied_life_requirement);
    }
    #[test]
    fn rejects_invalid_inputs_including_zero_speed_and_load() {
        for v in [
            BearingInput { speed_rpm: 0.0, ..input() },
            BearingInput { equivalent_dynamic_load_n: 0.0, ..input() },
            BearingInput { dynamic_rating_n: f64::NAN, ..input() },
            BearingInput { required_life_hours: f64::INFINITY, ..input() },
        ] {
            assert!(screen(v).is_err());
        }
    }
}
