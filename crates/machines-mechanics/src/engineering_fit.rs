//! Declared diameter-limit analysis for a coaxial shaft and bore.
//! Numerical screening only: input limits and material assumptions are not verified.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiameterLimits {
    pub min_mm: f64,
    pub max_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClearanceLimits {
    /// Negative values mean diametral interference, positive values mean clearance.
    pub min_mm: f64,
    pub max_mm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitScreen {
    pub diametral_mm: ClearanceLimits,
    pub radial_mm: ClearanceLimits,
    pub within_declared_limits: bool,
}

/// Worst-case fit from independent limits, with explicit desired diametral limits.
/// A numerical pass is conditional on supplied inputs; it is not proof of manufacture,
/// concentricity, thermal fit, deflection, contact pressure, retention, or suitability.
pub fn screen_fit(shaft: DiameterLimits, bore: DiameterLimits, allowed: ClearanceLimits) -> Result<FitScreen, &'static str> {
    let limits = [shaft.min_mm, shaft.max_mm, bore.min_mm, bore.max_mm, allowed.min_mm, allowed.max_mm];
    if limits.iter().any(|x| !x.is_finite()) {
        return Err("non-finite diameter or clearance limit");
    }
    if shaft.min_mm <= 0.0 || bore.min_mm <= 0.0 || shaft.min_mm > shaft.max_mm || bore.min_mm > bore.max_mm || allowed.min_mm > allowed.max_mm {
        return Err("invalid diameter or clearance interval");
    }
    let min = bore.min_mm - shaft.max_mm;
    let max = bore.max_mm - shaft.min_mm;
    if !min.is_finite() || !max.is_finite() {
        return Err("clearance arithmetic overflow");
    }
    Ok(FitScreen {
        diametral_mm: ClearanceLimits { min_mm: min, max_mm: max },
        radial_mm: ClearanceLimits { min_mm: min / 2.0, max_mm: max / 2.0 },
        within_declared_limits: min >= allowed.min_mm && max <= allowed.max_mm,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }
    #[test]
    fn clearance_and_radial_limits_use_worst_case_pairing() {
        let s = screen_fit(
            DiameterLimits { min_mm: 19.98, max_mm: 20.0 },
            DiameterLimits { min_mm: 20.02, max_mm: 20.05 },
            ClearanceLimits { min_mm: 0.019, max_mm: 0.071 },
        )
        .unwrap();
        near(s.diametral_mm.min_mm, 0.02);
        near(s.diametral_mm.max_mm, 0.07);
        near(s.radial_mm.min_mm, 0.01);
        near(s.radial_mm.max_mm, 0.035);
        assert!(s.within_declared_limits);
    }
    #[test]
    fn interference_and_transition_fits_are_not_misclassified() {
        let s = screen_fit(
            DiameterLimits { min_mm: 10.01, max_mm: 10.03 },
            DiameterLimits { min_mm: 10.0, max_mm: 10.02 },
            ClearanceLimits { min_mm: -0.04, max_mm: 0.02 },
        )
        .unwrap();
        near(s.diametral_mm.min_mm, -0.03);
        near(s.diametral_mm.max_mm, 0.01);
        assert!(s.within_declared_limits);
        assert!(
            !screen_fit(
                DiameterLimits { min_mm: 10.01, max_mm: 10.03 },
                DiameterLimits { min_mm: 10.0, max_mm: 10.02 },
                ClearanceLimits { min_mm: 0.0, max_mm: 1.0 }
            )
            .unwrap()
            .within_declared_limits
        );
    }
    #[test]
    fn refuses_reversed_nonpositive_and_nonfinite_limits() {
        let shaft = DiameterLimits { min_mm: 10.0, max_mm: 10.1 };
        let allowed = ClearanceLimits { min_mm: 0.0, max_mm: 1.0 };
        assert!(screen_fit(shaft, DiameterLimits { min_mm: 2.0, max_mm: 1.0 }, allowed).is_err());
        assert!(screen_fit(shaft, DiameterLimits { min_mm: 0.0, max_mm: 1.0 }, allowed).is_err());
        assert!(screen_fit(shaft, DiameterLimits { min_mm: f64::NAN, max_mm: 1.0 }, allowed).is_err());
        assert!(screen_fit(shaft, shaft, ClearanceLimits { min_mm: 2.0, max_mm: 1.0 }).is_err());
    }

    #[test]
    fn worst_case_interval_contains_all_four_extreme_pairs() {
        let mut state = 0x9248_1923_a341_1837_u64;
        let mut sample = || { state ^= state << 13; state ^= state >> 7; state ^= state << 17; (state % 1024) as f64 / 1024.0 };
        for _ in 0..10_000 {
            let shaft_min = 10.0 + sample();
            let shaft_max = shaft_min + sample();
            let bore_min = 10.0 + sample();
            let bore_max = bore_min + sample();
            let actual = screen_fit(DiameterLimits { min_mm:shaft_min, max_mm:shaft_max }, DiameterLimits { min_mm:bore_min, max_mm:bore_max }, ClearanceLimits { min_mm:-2.0, max_mm:2.0 }).unwrap();
            let corners = [bore_min-shaft_min, bore_min-shaft_max, bore_max-shaft_min, bore_max-shaft_max];
            assert_eq!(actual.diametral_mm.min_mm,corners.iter().copied().fold(f64::INFINITY,f64::min));
            assert_eq!(actual.diametral_mm.max_mm,corners.iter().copied().fold(f64::NEG_INFINITY,f64::max));
            assert!(actual.within_declared_limits);
        }
    }
}
