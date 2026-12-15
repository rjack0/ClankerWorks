//! Detached shaft candidate to native CAD requirement preparation.
//! This produces requested checks; it does not execute, validate or commit CAD.
use crate::engineering_episode::Requirement;
use crate::engineering_graph::{Candidate, Check, Unit};

/// Optional ideal concentric cylindrical bore, used to derive an annular volume check.
/// Bounds and volume do not prove bore concentricity or topology.
#[derive(Clone, Debug)]
pub struct EnvelopeBore {
    pub inner_radial_offset_mm: f64,
    pub volume_tolerance_mm3: f64,
}

/// Axis-aligned envelope coupled to the shaft outside radius. Bounds checks do not
/// establish bearing fits, contacts, gear teeth, strength, tolerances or physical validity.
#[derive(Clone, Debug)]
pub struct EnvelopeBinding {
    pub feature_id: u64,
    pub body_name: String,
    pub radial_offset_mm: f64,
    pub z_offset_mm: f64,
    pub height_mm: f64,
    pub tolerance_mm: f64,
    pub bore: Option<EnvelopeBore>,
}

/// Declared support envelopes and load position, relative to the shaft origin in mm.
/// This checks geometric centers only; it does not establish bearing contact or stiffness.
#[derive(Clone, Debug)]
pub struct SupportBinding {
    pub first_feature_id: u64,
    pub second_feature_id: u64,
    pub load_z_offset_mm: f64,
    pub tolerance_mm: f64,
}

/// Ratings and speed for a pair under the explicit centered radial-only assumption.
#[derive(Clone, Debug)]
pub struct BearingPairBinding {
    pub kind: crate::engineering_bearing::BearingKind,
    pub first_dynamic_rating_n: f64,
    pub second_dynamic_rating_n: f64,
    pub speed_rpm: f64,
    pub required_life_hours: f64,
}

/// Optional ideal torsion screening inputs; limits and model applicability remain user supplied.
#[derive(Clone, Debug)]
pub struct TorsionBinding {
    pub torque_nm: f64,
    pub shear_modulus_pa: f64,
    pub allowable_shear_pa: f64,
    pub max_twist_rad: f64,
}

/// Supplied material and torque for an ideal static center-load strength screen.
#[derive(Clone, Debug)]
pub struct StrengthBinding { pub yield_strength_pa:f64, pub required_safety_factor:f64, pub torque_nm:f64 }

/// A gear definition's local, centered bore, coupled to the shaft diameter.
/// This is a nominal geometric relation; fit tolerances, position and contact remain unknown.
#[derive(Clone, Debug)]
pub struct GearBinding {
    pub component_id: u64,
    pub radial_clearance_mm: f64,
    pub face_width_mm: f64,
    pub tolerance_mm: f64,
    pub fit: Option<GearFitBinding>,
}

/// Signed dimensional deviations from nominal and required diametral clearance limits.
#[derive(Clone, Debug)]
pub struct GearFitBinding {
    pub shaft_lower_deviation_mm: f64,
    pub shaft_upper_deviation_mm: f64,
    pub bore_lower_deviation_mm: f64,
    pub bore_upper_deviation_mm: f64,
    pub min_diametral_clearance_mm: f64,
    pub max_diametral_clearance_mm: f64,
}

/// Flat mounting plate and fixed, through-cut nominal bolt pattern relative to shaft origin.
/// Face checks establish axes, not hole extent, fastener strength, or joint contact.
#[derive(Clone, Debug)]
pub struct MountingBinding {
    pub feature_id: u64,
    pub body_name: String,
    pub corner_xy_mm: [f64; 2],
    pub length_mm: f64,
    pub width_mm: f64,
    pub z_offset_mm: f64,
    pub thickness_mm: f64,
    pub clearance_offset_mm: f64,
    pub holes: Vec<MountHole>,
    pub tolerance_mm: f64,
    pub volume_tolerance_mm3: f64,
}
#[derive(Clone, Debug)]
pub struct MountHole { pub center_xy_mm: [f64; 2], pub radius_mm: f64 }

/// Native cylinder axis is +Z, and the origin is the centre of the bottom end face, in mm.
#[derive(Clone, Debug)]
pub struct ShaftBinding {
    pub diameter_node: String,
    pub bore_node: String,
    pub bore_ratio_node: String,
    /// Full native shaft length; the beam span may be shorter.
    pub length_node: String,
    /// Load-model span, defaults to length_node for existing records.
    pub analysis_span_node: Option<String>,
    pub feature_id: u64,
    pub body_name: String,
    pub origin_mm: [f64; 3],
    /// Both tolerances must be strictly positive and capped by this module.
    pub bounds_tolerance_mm: f64,
    pub volume_tolerance_mm3: f64,
    pub envelopes: Vec<EnvelopeBinding>,
    pub torsion: Option<TorsionBinding>,
    pub supports: Option<SupportBinding>,
    pub bearing_life: Option<BearingPairBinding>,
    pub gear: Option<GearBinding>,
    pub mounting: Option<MountingBinding>,
    pub strength: Option<StrengthBinding>,
}

/// Read-only preparation output. Native episode must execute and pass these checks;
/// even then, bounds and volume do not prove the internal bore's topology or location.
#[derive(Clone, Debug)]
pub struct PreparedShaftChecks {
    requirements: Vec<Requirement>,
    outer_diameter_mm: f64,
    bore_diameter_mm: f64,
    length_mm: f64,
    analytic_status: Check,
    torsion: Option<crate::engineering_torsion::TorsionResult>,
    bearing_life: Option<[crate::engineering_bearing::BearingResult; 2]>,
    gear_fit: Option<crate::engineering_fit::FitScreen>,
    strength: Option<crate::engineering_shaft_strength::ResultScreen>,
}
impl PreparedShaftChecks {
    pub fn requirements(&self) -> &[Requirement] {
        &self.requirements
    }
    pub fn outer_diameter_mm(&self) -> f64 {
        self.outer_diameter_mm
    }
    pub fn bore_diameter_mm(&self) -> f64 {
        self.bore_diameter_mm
    }
    pub fn length_mm(&self) -> f64 {
        self.length_mm
    }
    pub fn analytic_status(&self) -> Check {
        self.analytic_status
    }
    pub fn torsion(&self) -> Option<crate::engineering_torsion::TorsionResult> {
        self.torsion
    }
    pub fn bearing_life(&self) -> Option<[crate::engineering_bearing::BearingResult; 2]> {
        self.bearing_life
    }
    pub fn gear_fit(&self) -> Option<crate::engineering_fit::FitScreen> {
        self.gear_fit
    }
    pub fn strength(&self) -> Option<crate::engineering_shaft_strength::ResultScreen> { self.strength }
}

pub fn prepare_shaft_checks(candidate: &Candidate, b: &ShaftBinding) -> Result<PreparedShaftChecks, String> {
    if candidate.receipt().shaft_deflection_check != Check::Pass || candidate.graph().check_all() != Check::Pass {
        return Err("candidate shaft check missing or not passing".into());
    }
    if b.feature_id == 0 || b.body_name.trim().is_empty() || b.body_name.len() > 256 {
        return Err("invalid native feature identity".into());
    }
    if b.origin_mm.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
        || !(1e-9..=0.001).contains(&b.bounds_tolerance_mm)
        || !(1e-9..=0.001).contains(&b.volume_tolerance_mm3)
    {
        return Err("origin or tolerance outside supported bounds".into());
    }
    let get = |name: &str, unit: Unit| -> Result<f64, String> {
        let q = candidate.graph().get(name).ok_or_else(|| format!("missing node {name}"))?;
        if q.unit != unit || !q.value.is_finite() {
            return Err(format!("invalid unit or value at {name}"));
        }
        Ok(q.value)
    };
    let d = get(&b.diameter_node, Unit::Metre)?;
    let bore = get(&b.bore_node, Unit::Metre)?;
    let ratio = get(&b.bore_ratio_node, Unit::Ratio)?;
    let length = get(&b.length_node, Unit::Metre)?;
    let span_node = b.analysis_span_node.as_deref().unwrap_or(&b.length_node);
    let span = get(span_node, Unit::Metre)?;
    // Named dimensions must be associated with an actually checked shaft operation,
    // not merely values with the correct units. Validate this via the graph API.
    if !candidate.graph().checked_shaft_matches(&b.diameter_node, span_node, &b.bore_ratio_node) {
        return Err("dimension nodes do not bind the checked shaft operation".into());
    }
    if !(1e-6..=100.0).contains(&d)
        || !(1e-4..=100.0).contains(&length)
        || !(1e-4..=length).contains(&span)
        || !(0.0..=0.95).contains(&ratio)
        || bore < 0.0
        || bore >= d
        || (bore - d * ratio).abs() > (d * 1e-12).max(1e-15)
    {
        return Err("shaft dimensions or bore ratio inconsistent".into());
    }
    let (d_mm, bore_mm, length_mm) = (d * 1000.0, bore * 1000.0, length * 1000.0);
    let radius_mm = d_mm / 2.0;
    let [x, y, z] = b.origin_mm;
    let min_mm = [x - radius_mm, y - radius_mm, z];
    let max_mm = [x + radius_mm, y + radius_mm, z + length_mm];
    let volume_mm3 = std::f64::consts::PI / 4.0 * (d_mm * d_mm - bore_mm * bore_mm) * length_mm;
    if min_mm.iter().chain(max_mm.iter()).any(|v| !v.is_finite()) || !volume_mm3.is_normal() || volume_mm3 <= 0.0 {
        return Err("non-finite native geometry check".into());
    }
    let mut requirements = vec![
        Requirement::BodyBounds { feature_id: b.feature_id, body_name: b.body_name.clone(), min_mm, max_mm, tolerance_mm: b.bounds_tolerance_mm },
        Requirement::BodyVolume {
            feature_id: b.feature_id,
            body_name: b.body_name.clone(),
            equals_mm3: volume_mm3,
            tolerance_mm3: b.volume_tolerance_mm3,
        },
    ];
    if b.envelopes.len() > 30 {
        return Err("at most 30 envelope checks are supported".into());
    }
    let mut identities = std::collections::BTreeSet::from([(b.feature_id, b.body_name.clone())]);
    for envelope in &b.envelopes {
        if envelope.feature_id == 0
            || envelope.body_name.trim().is_empty()
            || envelope.body_name.len() > 256
            || !identities.insert((envelope.feature_id, envelope.body_name.clone()))
            || !envelope.radial_offset_mm.is_finite()
            || envelope.radial_offset_mm.abs() > 1e6
            || !envelope.z_offset_mm.is_finite()
            || envelope.z_offset_mm.abs() > 1e6
            || !(1e-6..=1e6).contains(&envelope.height_mm)
            || !(1e-9..=0.001).contains(&envelope.tolerance_mm)
        {
            return Err("invalid or duplicate envelope binding".into());
        }
        let r = radius_mm + envelope.radial_offset_mm;
        if !r.is_finite() || r <= 0.0 || r > 1e6 {
            return Err("invalid envelope radius".into());
        }
        let lower = z + envelope.z_offset_mm;
        let upper = lower + envelope.height_mm;
        let min_mm = [x - r, y - r, lower];
        let max_mm = [x + r, y + r, upper];
        if min_mm.iter().chain(max_mm.iter()).any(|v| !v.is_finite()) {
            return Err("non-finite envelope bounds".into());
        }
        requirements.push(Requirement::BodyBounds {
            feature_id: envelope.feature_id,
            body_name: envelope.body_name.clone(),
            min_mm,
            max_mm,
            tolerance_mm: envelope.tolerance_mm,
        });
        if let Some(bore) = &envelope.bore {
            if !bore.inner_radial_offset_mm.is_finite()
                || bore.inner_radial_offset_mm.abs() > 1e6
                || !(1e-9..=0.001).contains(&bore.volume_tolerance_mm3)
            {
                return Err("invalid envelope bore binding".into());
            }
            let inner = radius_mm + bore.inner_radial_offset_mm;
            if !inner.is_finite() || inner <= 0.0 || inner >= r {
                return Err("invalid envelope bore radius".into());
            }
            let volume = std::f64::consts::PI * (r * r - inner * inner) * envelope.height_mm;
            if !volume.is_normal() || volume <= 0.0 {
                return Err("invalid envelope volume".into());
            }
            requirements.push(Requirement::BodyVolume {
                feature_id: envelope.feature_id,
                body_name: envelope.body_name.clone(),
                equals_mm3: volume,
                tolerance_mm3: bore.volume_tolerance_mm3,
            });
            requirements.push(Requirement::CylinderAxis {
                feature_id: envelope.feature_id,
                body_name: envelope.body_name.clone(),
                center_xy_mm: [x, y],
                radius_mm: inner,
                z_mm: [lower, upper],
                tolerance_mm: envelope.tolerance_mm,
            });
        }
    }
    if let Some(m) = &b.mounting {
        let vals = [m.corner_xy_mm[0],m.corner_xy_mm[1],m.length_mm,m.width_mm,m.z_offset_mm,m.thickness_mm,m.clearance_offset_mm,m.tolerance_mm,m.volume_tolerance_mm3];
        if m.feature_id == 0 || m.body_name.trim().is_empty() || m.body_name.len() > 256
            || vals.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
            || m.length_mm <= 0.0 || m.width_mm <= 0.0 || m.thickness_mm <= 0.0
            || !(0.0..=1000.0).contains(&m.clearance_offset_mm)
            || !(1e-9..=0.001).contains(&m.tolerance_mm)
            || !(1e-9..=1.0).contains(&m.volume_tolerance_mm3) || m.holes.len() > 16 {
            return Err("invalid mounting binding".into());
        }
        let cr = radius_mm + m.clearance_offset_mm;
        let xmin=m.corner_xy_mm[0]; let ymin=m.corner_xy_mm[1];
        let xmax=xmin+m.length_mm; let ymax=ymin+m.width_mm;
        let inside=|cx:f64,cy:f64,r:f64| cx-r>xmin && cx+r<xmax && cy-r>ymin && cy+r<ymax;
        if !cr.is_finite() || cr <= 0.0 || !inside(0.0,0.0,cr) { return Err("mounting clearance exceeds plate".into()); }
        let mut holes_area=0.0;
        for (i,h) in m.holes.iter().enumerate() {
            let [hx,hy]=h.center_xy_mm; let r=h.radius_mm;
            if !hx.is_finite() || !hy.is_finite() || !r.is_finite() || hx.abs()>1e6 || hy.abs()>1e6 || r<=0.0 || r>1e6
                || !inside(hx,hy,r) || hx.hypot(hy)<=cr+r {
                return Err("mounting hole is invalid or intersects clearance".into());
            }
            if m.holes[..i].iter().any(|other| (hx-other.center_xy_mm[0]).hypot(hy-other.center_xy_mm[1])<=r+other.radius_mm) {
                return Err("mounting holes intersect".into());
            }
            holes_area+=std::f64::consts::PI*r*r;
        }
        let lower=z+m.z_offset_mm; let upper=lower+m.thickness_mm;
        let volume=(m.length_mm*m.width_mm-std::f64::consts::PI*cr*cr-holes_area)*m.thickness_mm;
        if !volume.is_normal() || volume<=0.0 || !upper.is_finite() { return Err("invalid mounting volume".into()); }
        requirements.push(Requirement::BodyBounds { feature_id:m.feature_id,body_name:m.body_name.clone(),
            min_mm:[x+xmin,y+ymin,lower],max_mm:[x+xmax,y+ymax,upper],tolerance_mm:m.tolerance_mm });
        requirements.push(Requirement::BodyVolume { feature_id:m.feature_id,body_name:m.body_name.clone(),equals_mm3:volume,tolerance_mm3:m.volume_tolerance_mm3 });
        requirements.push(Requirement::CylinderAxis { feature_id:m.feature_id,body_name:m.body_name.clone(),center_xy_mm:[x,y],radius_mm:cr,z_mm:[lower,upper],tolerance_mm:m.tolerance_mm });
        requirements.push(Requirement::CylinderClear { feature_id:m.feature_id,body_name:m.body_name.clone(),center_xy_mm:[x,y],radius_mm:cr,z_mm:[lower,upper] });
        for h in &m.holes { requirements.push(Requirement::CylinderAxis { feature_id:m.feature_id,body_name:m.body_name.clone(),
            center_xy_mm:[x+h.center_xy_mm[0],y+h.center_xy_mm[1]],radius_mm:h.radius_mm,z_mm:[lower,upper],tolerance_mm:m.tolerance_mm });
            requirements.push(Requirement::CylinderClear { feature_id:m.feature_id,body_name:m.body_name.clone(),
                center_xy_mm:[x+h.center_xy_mm[0],y+h.center_xy_mm[1]],radius_mm:h.radius_mm,z_mm:[lower,upper] }); }
    }
    let mut gear_fit = None;
    if let Some(gear) = &b.gear {
        if gear.component_id == 0
            || !gear.radial_clearance_mm.is_finite()
            || !(0.0..=1000.0).contains(&gear.radial_clearance_mm)
            || !gear.face_width_mm.is_finite()
            || !(1e-6..=1e6).contains(&gear.face_width_mm)
            || !(1e-9..=0.001).contains(&gear.tolerance_mm)
        {
            return Err("invalid gear binding".into());
        }
        let bore_radius = radius_mm + gear.radial_clearance_mm;
        if !bore_radius.is_finite() || bore_radius <= 0.0 || bore_radius > 1e6 {
            return Err("invalid gear bore".into());
        }
        if let Some(fit) = &gear.fit {
            use crate::engineering_fit::{ClearanceLimits, DiameterLimits, screen_fit};
            let values = [
                fit.shaft_lower_deviation_mm,
                fit.shaft_upper_deviation_mm,
                fit.bore_lower_deviation_mm,
                fit.bore_upper_deviation_mm,
                fit.min_diametral_clearance_mm,
                fit.max_diametral_clearance_mm,
            ];
            if values.iter().any(|v| !v.is_finite() || v.abs() > 1000.0) {
                return Err("invalid gear fit limits".into());
            }
            let nominal_bore = bore_radius * 2.0;
            let screened = screen_fit(
                DiameterLimits { min_mm: d_mm + fit.shaft_lower_deviation_mm, max_mm: d_mm + fit.shaft_upper_deviation_mm },
                DiameterLimits { min_mm: nominal_bore + fit.bore_lower_deviation_mm, max_mm: nominal_bore + fit.bore_upper_deviation_mm },
                ClearanceLimits { min_mm: fit.min_diametral_clearance_mm, max_mm: fit.max_diametral_clearance_mm },
            )
            .map_err(str::to_string)?;
            if !screened.within_declared_limits {
                return Err("declared gear fit limits failed".into());
            }
            gear_fit = Some(screened);
        }
        requirements.push(Requirement::ComponentCylinderAxis {
            component_id: gear.component_id,
            center_xy_mm: [0.0, 0.0],
            radius_mm: bore_radius,
            z_mm: [0.0, gear.face_width_mm],
            tolerance_mm: gear.tolerance_mm,
        });
    }
    if requirements.len() > 32 {
        return Err("at most 32 native checks are supported".into());
    }
    if let Some(supports) = &b.supports {
        if supports.first_feature_id == supports.second_feature_id
            || !supports.load_z_offset_mm.is_finite()
            || !(1e-9..=0.001).contains(&supports.tolerance_mm)
        {
            return Err("invalid support binding".into());
        }
        let mut first_matches = b.envelopes.iter().filter(|e| e.feature_id == supports.first_feature_id);
        let first = first_matches.next().ok_or("first support envelope missing")?;
        let mut second_matches = b.envelopes.iter().filter(|e| e.feature_id == supports.second_feature_id);
        let second = second_matches.next().ok_or("second support envelope missing")?;
        if first_matches.next().is_some() || second_matches.next().is_some() {
            return Err("ambiguous support feature identity".into());
        }
        let first_center = first.z_offset_mm + first.height_mm / 2.0;
        let second_center = second.z_offset_mm + second.height_mm / 2.0;
        let actual_span = (second_center - first_center).abs();
        let midpoint = (first_center + second_center) / 2.0;
        // A bounding-box center can differ from its nominal center by its bounds tolerance.
        // Reserve that worst-case uncertainty before declaring a span or midpoint match.
        let center_uncertainty = first.tolerance_mm + second.tolerance_mm;
        if !actual_span.is_finite()
            || !midpoint.is_finite()
            || (actual_span - span * 1000.0).abs() + center_uncertainty > supports.tolerance_mm
            || (supports.load_z_offset_mm - midpoint).abs() + center_uncertainty / 2.0 > supports.tolerance_mm
            || first_center < 0.0
            || second_center < 0.0
            || first_center > length_mm
            || second_center > length_mm
        {
            return Err("declared support centers or load position do not match the beam model".into());
        }
        if !candidate
            .graph()
            .definition()
            .into_iter()
            .any(|(id, op)| id == b.diameter_node && matches!(op, crate::engineering_graph::Operation::SupportedShaftDiameter { .. }))
        {
            return Err("support pair requires the simply supported center-load model".into());
        }
    }
    let bearing_life = if let Some(pair) = &b.bearing_life {
        if b.supports.is_none() {
            return Err("bearing life requires declared support centers and centered load".into());
        }
        let shaft = candidate.graph().definition().into_iter().find(|(id, _)| id == &b.diameter_node).ok_or("missing shaft model")?.1;
        let load_id = match shaft {
            crate::engineering_graph::Operation::SupportedShaftDiameter { load, .. } => load,
            _ => return Err("bearing pair requires simply supported shaft model".into()),
        };
        let force = candidate.graph().get(&load_id).ok_or("missing beam load")?;
        if force.unit != Unit::Newton || !force.value.is_finite() || force.value <= 0.0 {
            return Err("invalid beam load".into());
        }
        let run = |rating| {
            crate::engineering_bearing::screen(crate::engineering_bearing::BearingInput {
                kind: pair.kind,
                dynamic_rating_n: rating,
                equivalent_dynamic_load_n: force.value / 2.0,
                speed_rpm: pair.speed_rpm,
                required_life_hours: pair.required_life_hours,
            })
            .map_err(str::to_string)
        };
        let first = run(pair.first_dynamic_rating_n)?;
        let second = run(pair.second_dynamic_rating_n)?;
        if !first.meets_supplied_life_requirement || !second.meets_supplied_life_requirement {
            return Err("mandatory basic bearing-life screen failed".into());
        }
        Some([first, second])
    } else {
        None
    };
    let torsion = if let Some(t) = &b.torsion {
        let result = crate::engineering_torsion::screen(crate::engineering_torsion::TorsionInput {
            torque_nm: t.torque_nm,
            length_m: length,
            outer_diameter_m: d,
            inner_diameter_m: bore,
            shear_modulus_pa: t.shear_modulus_pa,
            allowable_shear_pa: t.allowable_shear_pa,
            max_twist_rad: t.max_twist_rad,
        })
        .map_err(str::to_string)?;
        if !result.stress_within_limit || !result.twist_within_limit {
            return Err("mandatory ideal torsion screen failed".into());
        }
        Some(result)
    } else {
        None
    };
    let strength=if let Some(s)=&b.strength {
        if b.supports.is_none() { return Err("strength screen requires declared supported shaft geometry".into()); }
        let shaft=candidate.graph().definition().into_iter().find(|(id,_)|id==&b.diameter_node).ok_or("missing shaft model")?.1;
        let load=match shaft {crate::engineering_graph::Operation::SupportedShaftDiameter {load,..}=>load,_=>return Err("strength screen requires supported shaft model".into())};
        let force=candidate.graph().get(&load).ok_or("missing beam load")?;
        if force.unit!=Unit::Newton || !force.value.is_finite() || force.value<=0.0 { return Err("invalid beam load".into()); }
        let result=crate::engineering_shaft_strength::screen(crate::engineering_shaft_strength::Input {
            bending_moment_nm:force.value*span/4.0,torque_nm:s.torque_nm,outer_diameter_m:d,inner_diameter_m:bore,
            yield_strength_pa:s.yield_strength_pa,required_safety_factor:s.required_safety_factor
        }).map_err(str::to_string)?;
        if !result.passes { return Err("mandatory ideal shaft strength screen failed".into()); }
        Some(result)
    } else { None };
    Ok(PreparedShaftChecks {
        requirements,
        outer_diameter_mm: d_mm,
        bore_diameter_mm: bore_mm,
        length_mm,
        analytic_status: Check::Pass,
        torsion,
        bearing_life,
        gear_fit,
        strength,
    })
}

#[cfg(test)]
mod bridge_tests {
    use super::*;
    use crate::engineering_episode::Requirement;
    use crate::engineering_graph::*;
    fn input(value: f64, unit: Unit) -> Operation {
        Operation::Input(Quantity::new(value, unit))
    }
    fn candidate() -> Candidate {
        let g = Graph::new(
            vec![
                ("load".into(), input(1000., Unit::Newton)),
                ("length".into(), input(0.15, Unit::Metre)),
                ("e".into(), input(210e9, Unit::Pascal)),
                ("limit".into(), input(0.000005, Unit::Metre)),
                ("ratio".into(), input(0.5, Unit::Ratio)),
                (
                    "d".into(),
                    Operation::ShaftDiameter {
                        load: "load".into(),
                        length: "length".into(),
                        modulus: "e".into(),
                        deflection: "limit".into(),
                        bore_ratio: "ratio".into(),
                    },
                ),
                ("bore".into(), Operation::MultiplyRatio { source: "d".into(), ratio: "ratio".into() }),
                ("other_length".into(), input(0.15, Unit::Metre)),
                ("full_length".into(), input(0.20, Unit::Metre)),
                ("fake_bore".into(), input(0.001, Unit::Metre)),
            ],
            vec!["d".into()],
        )
        .unwrap();
        g.prepare(0, "load", Quantity::new(2000., Unit::Newton)).unwrap()
    }
    fn binding() -> ShaftBinding {
        ShaftBinding {
            diameter_node: "d".into(),
            bore_node: "bore".into(),
            bore_ratio_node: "ratio".into(),
            length_node: "length".into(),
            analysis_span_node: None,
            feature_id: 2,
            body_name: "Shaft".into(),
            origin_mm: [0., 0., 0.],
            bounds_tolerance_mm: 0.0001,
            volume_tolerance_mm3: 0.0001,
            envelopes: vec![],
            torsion: None,
            supports: None,
            bearing_life: None,
            gear: None,
            mounting: None,
            strength: None,
        }
    }
    #[test]
    fn gear_bore_requirement_follows_candidate_and_refuses_invalid_binding() {
        let c = candidate();
        let mut b = binding();
        b.gear = Some(GearBinding { component_id: 7, radial_clearance_mm: 0.1, face_width_mm: 10.0, tolerance_mm: 0.0001, fit: None });
        let initial = prepare_shaft_checks(&c, &b).unwrap();
        let first = match &initial.requirements()[2] {
            Requirement::ComponentCylinderAxis { component_id, radius_mm, z_mm, .. } => {
                assert_eq!(*component_id, 7);
                assert_eq!(*z_mm, [0.0, 10.0]);
                *radius_mm
            }
            _ => panic!("missing gear cylinder check"),
        };
        assert!((first - initial.outer_diameter_mm() / 2.0 - 0.1).abs() < 1e-9);
        let changed = c.graph().prepare(c.graph().revision(), "load", Quantity::new(4000.0, Unit::Newton)).unwrap();
        let next = prepare_shaft_checks(&changed, &b).unwrap();
        assert!(next.outer_diameter_mm() > initial.outer_diameter_mm());
        assert!(
            matches!(&next.requirements()[2], Requirement::ComponentCylinderAxis {radius_mm,..} if (*radius_mm - next.outer_diameter_mm()/2.0 - 0.1).abs() < 1e-9)
        );
        b.gear.as_mut().unwrap().fit = Some(GearFitBinding {
            shaft_lower_deviation_mm: -0.01,
            shaft_upper_deviation_mm: 0.0,
            bore_lower_deviation_mm: 0.0,
            bore_upper_deviation_mm: 0.01,
            min_diametral_clearance_mm: 0.19,
            max_diametral_clearance_mm: 0.23,
        });
        let fit = prepare_shaft_checks(&changed, &b).unwrap().gear_fit().unwrap();
        assert!((fit.diametral_mm.min_mm - 0.2).abs() < 1e-9);
        assert!((fit.diametral_mm.max_mm - 0.22).abs() < 1e-9);
        b.gear.as_mut().unwrap().fit.as_mut().unwrap().min_diametral_clearance_mm = 0.21;
        assert!(prepare_shaft_checks(&changed, &b).is_err());
        b.gear.as_mut().unwrap().radial_clearance_mm = -1.0;
        assert!(prepare_shaft_checks(&c, &b).is_err());
    }

    #[test]
    fn mounting_checks_follow_shaft_and_reject_collisions() {
        let c=candidate(); let mut b=binding();
        b.mounting=Some(MountingBinding { feature_id:8,body_name:"MountPlate".into(),corner_xy_mm:[-500.,-500.],
            length_mm:1000.,width_mm:1000.,z_offset_mm:4.,thickness_mm:6.,clearance_offset_mm:8.1,
            holes:vec![MountHole{center_xy_mm:[-400.,0.],radius_mm:3.},MountHole{center_xy_mm:[400.,0.],radius_mm:3.}],
            tolerance_mm:0.0001,volume_tolerance_mm3:0.0001 });
        let prepared=prepare_shaft_checks(&c,&b).unwrap();
        assert_eq!(prepared.requirements().iter().filter(|r|matches!(r,Requirement::CylinderAxis {feature_id:8,..})).count(),3);
        b.mounting.as_mut().unwrap().holes[0].center_xy_mm=[0.,0.];
        assert!(prepare_shaft_checks(&c,&b).is_err());
        b.mounting.as_mut().unwrap().holes[0].center_xy_mm=[400.,0.];
        assert!(prepare_shaft_checks(&c,&b).is_err());
    }

    #[test]
    fn generates_correct_typed_cad_checks_for_candidate() {
        let prepared = prepare_shaft_checks(&candidate(), &binding()).unwrap();
        assert!((prepared.outer_diameter_mm() - 82.60627).abs() < 0.00002);
        assert!((prepared.bore_diameter_mm() - prepared.outer_diameter_mm() * 0.5).abs() < 1e-10);
        assert_eq!(prepared.length_mm(), 150.0);
        match &prepared.requirements()[0] {
            Requirement::BodyBounds { feature_id, body_name, min_mm, max_mm, .. } => {
                assert_eq!(*feature_id, 2);
                assert_eq!(body_name, "Shaft");
                assert!((max_mm[0] - min_mm[0] - prepared.outer_diameter_mm()).abs() < 1e-9);
                assert_eq!(max_mm[2], 150.0);
            }
            _ => panic!("wrong requirement"),
        }
        match &prepared.requirements()[1] {
            Requirement::BodyVolume { equals_mm3, .. } => {
                let v = std::f64::consts::PI * 150.0 * (prepared.outer_diameter_mm().powi(2) - prepared.bore_diameter_mm().powi(2)) / 4.0;
                assert!((equals_mm3 - v).abs() < 1e-8);
            }
            _ => panic!("wrong requirement"),
        }
    }
    #[test]
    fn envelope_checks_follow_the_shaft_radius_and_reject_bad_bindings() {
        let c = candidate();
        let mut b = binding();
        b.envelopes.push(EnvelopeBinding {
            feature_id: 3,
            body_name: "BearingEnvelope".into(),
            radial_offset_mm: 8.0,
            z_offset_mm: 20.0,
            height_mm: 15.0,
            tolerance_mm: 0.0001,
            bore: None,
        });
        let prepared = prepare_shaft_checks(&c, &b).unwrap();
        match &prepared.requirements()[2] {
            Requirement::BodyBounds { min_mm, max_mm, .. } => {
                assert!((max_mm[0] - min_mm[0] - prepared.outer_diameter_mm() - 16.0).abs() < 1e-9);
                assert_eq!(min_mm[2], 20.0);
                assert_eq!(max_mm[2], 35.0);
            }
            _ => panic!("expected native bounds check"),
        }
        let new_candidate = c.graph().prepare(c.graph().revision(), "load", Quantity::new(4000.0, Unit::Newton)).unwrap();
        let changed = prepare_shaft_checks(&new_candidate, &b).unwrap();
        assert!(changed.outer_diameter_mm() > prepared.outer_diameter_mm());
        match &changed.requirements()[2] {
            Requirement::BodyBounds { min_mm, max_mm, .. } => {
                assert!((max_mm[0] - min_mm[0] - changed.outer_diameter_mm() - 16.0).abs() < 1e-9)
            }
            _ => panic!("expected native bounds check"),
        }
        b.envelopes.push(b.envelopes[0].clone());
        assert!(prepare_shaft_checks(&c, &b).is_err());
        b.envelopes.pop();
        b.envelopes[0].radial_offset_mm = f64::NAN;
        assert!(prepare_shaft_checks(&c, &b).is_err());
    }

    #[test]
    fn supports_a_shorter_analysis_span_without_shortening_native_shaft() {
        let mut b = binding();
        b.analysis_span_node = Some("length".into());
        b.length_node = "full_length".into();
        let prepared = prepare_shaft_checks(&candidate(), &b).unwrap();
        assert_eq!(prepared.length_mm(), 200.0);
        b.analysis_span_node = Some("other_length".into());
        assert!(prepare_shaft_checks(&candidate(), &b).is_err());
    }

    #[test]
    fn support_centers_and_load_must_match_declared_beam_span() {
        let mut b = binding();
        b.envelopes = vec![
            EnvelopeBinding {
                feature_id: 3,
                body_name: "front".into(),
                radial_offset_mm: 8.0,
                z_offset_mm: 0.0,
                height_mm: 10.0,
                tolerance_mm: 0.0001,
                bore: None,
            },
            EnvelopeBinding {
                feature_id: 4,
                body_name: "rear".into(),
                radial_offset_mm: 8.0,
                z_offset_mm: 150.0,
                height_mm: 10.0,
                tolerance_mm: 0.0001,
                bore: None,
            },
        ];
        b.length_node = "full_length".into();
        b.analysis_span_node = Some("length".into());
        b.supports = Some(SupportBinding { first_feature_id: 3, second_feature_id: 4, load_z_offset_mm: 80.0, tolerance_mm: 0.001 });
        // Cantilever and simple supports are incompatible even when their numerical span matches.
        assert!(prepare_shaft_checks(&candidate(), &b).is_err());
        let mut ops = candidate().graph().definition();
        let shaft = &mut ops.iter_mut().find(|(id, _)| id == "d").unwrap().1;
        if let Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio } = shaft.clone() {
            *shaft = Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio };
        }
        let g = Graph::new(ops, vec!["d".into()]).unwrap();
        let supported = g.prepare(0, "load", Quantity::new(2000.0, Unit::Newton)).unwrap();
        assert!(prepare_shaft_checks(&supported, &b).is_ok());
        b.supports.as_mut().unwrap().tolerance_mm = 0.0001;
        assert!(prepare_shaft_checks(&supported, &b).is_err());
        b.supports.as_mut().unwrap().tolerance_mm = 0.001;
        b.supports.as_mut().unwrap().load_z_offset_mm += 1.0;
        assert!(prepare_shaft_checks(&supported, &b).is_err());
        b.supports.as_mut().unwrap().load_z_offset_mm -= 1.0;
        b.envelopes[1].z_offset_mm += 1.0;
        assert!(prepare_shaft_checks(&supported, &b).is_err());
    }

    #[test]
    fn bearing_life_recomputes_with_load_and_refuses_short_life() {
        let mut b = binding();
        b.envelopes = vec![
            EnvelopeBinding {
                feature_id: 3,
                body_name: "front".into(),
                radial_offset_mm: 8.0,
                z_offset_mm: 0.0,
                height_mm: 10.0,
                tolerance_mm: 0.0001,
                bore: None,
            },
            EnvelopeBinding {
                feature_id: 4,
                body_name: "rear".into(),
                radial_offset_mm: 8.0,
                z_offset_mm: 150.0,
                height_mm: 10.0,
                tolerance_mm: 0.0001,
                bore: None,
            },
        ];
        b.length_node = "full_length".into();
        b.analysis_span_node = Some("length".into());
        b.supports = Some(SupportBinding { first_feature_id: 3, second_feature_id: 4, load_z_offset_mm: 80.0, tolerance_mm: 0.001 });
        b.bearing_life = Some(BearingPairBinding {
            kind: crate::engineering_bearing::BearingKind::Ball,
            first_dynamic_rating_n: 10_000.0,
            second_dynamic_rating_n: 10_000.0,
            speed_rpm: 1000.0,
            required_life_hours: 100.0,
        });
        let mut ops = candidate().graph().definition();
        let shaft = &mut ops.iter_mut().find(|(id, _)| id == "d").unwrap().1;
        if let Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio } = shaft.clone() {
            *shaft = Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio };
        }
        let graph = Graph::new(ops, vec!["d".into()]).unwrap();
        let initial = graph.prepare(0, "load", Quantity::new(2000.0, Unit::Newton)).unwrap();
        let life = prepare_shaft_checks(&initial, &b).unwrap().bearing_life().unwrap();
        let changed = initial.graph().prepare(initial.graph().revision(), "load", Quantity::new(4000.0, Unit::Newton)).unwrap();
        let changed_life = prepare_shaft_checks(&changed, &b).unwrap().bearing_life().unwrap();
        assert!((changed_life[0].basic_life_hours / life[0].basic_life_hours - 0.125).abs() < 1e-12);
        b.strength=Some(StrengthBinding {yield_strength_pa:1e9,required_safety_factor:2.0,torque_nm:10.0});
        let initial_strength=prepare_shaft_checks(&initial,&b).unwrap().strength().unwrap();
        let changed_strength=prepare_shaft_checks(&changed,&b).unwrap().strength().unwrap();
        assert!(changed_strength.von_mises_pa>initial_strength.von_mises_pa);
        b.strength.as_mut().unwrap().yield_strength_pa=initial_strength.von_mises_pa*2.1;
        assert!(prepare_shaft_checks(&initial,&b).is_ok());
        assert!(prepare_shaft_checks(&changed,&b).is_err());
        b.strength=None;
        b.bearing_life.as_mut().unwrap().required_life_hours = life[0].basic_life_hours;
        assert!(prepare_shaft_checks(&initial, &b).is_ok());
        assert!(prepare_shaft_checks(&changed, &b).is_err());
        b.supports = None;
        assert!(prepare_shaft_checks(&initial, &b).is_err());
    }

    #[test]
    fn hollow_envelope_volume_follows_shaft_size_and_rejects_bad_bore() {
        let c = candidate();
        let mut b = binding();
        b.envelopes.push(EnvelopeBinding {
            feature_id: 3,
            body_name: "bearing".into(),
            radial_offset_mm: 8.0,
            z_offset_mm: 20.0,
            height_mm: 15.0,
            tolerance_mm: 0.0001,
            bore: Some(EnvelopeBore { inner_radial_offset_mm: 0.1, volume_tolerance_mm3: 0.0001 }),
        });
        let prepared = prepare_shaft_checks(&c, &b).unwrap();
        match &prepared.requirements()[3] {
            Requirement::BodyVolume { equals_mm3, .. } => {
                let r = prepared.outer_diameter_mm() / 2.0;
                let expected = std::f64::consts::PI * ((r + 8.0).powi(2) - (r + 0.1).powi(2)) * 15.0;
                assert!((equals_mm3 - expected).abs() < 1e-8);
            }
            _ => panic!("expected volume check"),
        }
        match &prepared.requirements()[4] {
            Requirement::CylinderAxis { feature_id, body_name, center_xy_mm, radius_mm, z_mm, tolerance_mm } => {
                assert_eq!((*feature_id, body_name.as_str()), (3, "bearing"));
                assert_eq!(*center_xy_mm, [0.0, 0.0]);
                assert!((*radius_mm - prepared.outer_diameter_mm() / 2.0 - 0.1).abs() < 1e-9);
                assert_eq!(*z_mm, [20.0, 35.0]);
                assert_eq!(*tolerance_mm, 0.0001);
            }
            _ => panic!("expected cylinder axis check"),
        }
        b.envelopes[0].bore.as_mut().unwrap().inner_radial_offset_mm = 9.0;
        assert!(prepare_shaft_checks(&c, &b).is_err());
    }

    #[test]
    fn optional_torsion_recomputes_and_failed_limits_refuse_candidate() {
        let c = candidate();
        let mut b = binding();
        b.torsion = Some(TorsionBinding { torque_nm: 100.0, shear_modulus_pa: 80e9, allowable_shear_pa: 100e6, max_twist_rad: 0.1 });
        let first = prepare_shaft_checks(&c, &b).unwrap().torsion().unwrap();
        let next = c.graph().prepare(c.graph().revision(), "load", Quantity::new(4000.0, Unit::Newton)).unwrap();
        let changed = prepare_shaft_checks(&next, &b).unwrap().torsion().unwrap();
        assert!(changed.maximum_shear_pa < first.maximum_shear_pa);
        // A reduced transverse load makes the deflection-sized diameter smaller; the unchanged
        // torque must be screened again and can invalidate the otherwise valid beam candidate.
        b.torsion.as_mut().unwrap().allowable_shear_pa = first.maximum_shear_pa * 1.01;
        assert!(prepare_shaft_checks(&c, &b).is_ok());
        let smaller = c.graph().prepare(c.graph().revision(), "load", Quantity::new(1000.0, Unit::Newton)).unwrap();
        assert!(prepare_shaft_checks(&smaller, &b).is_err());
        assert_eq!(c.graph().get("load").unwrap().value, 2000.0);
        b.torsion.as_mut().unwrap().allowable_shear_pa = 1.0;
        assert!(prepare_shaft_checks(&next, &b).is_err());
    }

    #[test]
    fn refuses_wrong_bore_or_unbound_length_even_if_value_matches() {
        let c = candidate();
        let mut b = binding();
        b.bore_node = "fake_bore".into();
        assert!(prepare_shaft_checks(&c, &b).is_err());
        b = binding();
        b.length_node = "other_length".into();
        assert!(prepare_shaft_checks(&c, &b).is_err());
    }
    #[test]
    fn refuses_unbounded_tolerances_bad_identity_and_nan() {
        let c = candidate();
        let mut b = binding();
        b.volume_tolerance_mm3 = 1.0;
        assert!(prepare_shaft_checks(&c, &b).is_err());
        b = binding();
        b.feature_id = 0;
        assert!(prepare_shaft_checks(&c, &b).is_err());
        b = binding();
        b.origin_mm[0] = f64::NAN;
        assert!(prepare_shaft_checks(&c, &b).is_err());
    }
}
