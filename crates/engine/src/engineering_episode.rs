//! A bounded, verified engineering edit on the authoritative session.
//!
//! This deliberately accepts only a small set of document commands. A checkpoint cannot undo
//! external effects, so new commands need a side-effect review before joining the allowlist.
//! A receipt describes execution and validation; it is not a physical certification.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Session, Snapshot, batch_failing, batch_preflight, schema::ParamCheck, timing};

const MAX_STEPS: usize = 128;
const MAX_REQUIREMENTS: usize = 32;

/// Deterministic post-edit checks supported by the episode executor.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Requirement {
    /// Compare an evaluated named length parameter in millimetres.
    ParameterLength { name: String, equals_mm: f64, tolerance_mm: f64 },
    /// The evaluated model has exactly this many top-level bodies.
    BodyCount { equals: usize },
    /// The authored timeline has exactly this many features.
    FeatureCount { equals: usize },
    /// Native kernel volume of one evaluated body (mm³, absolute tolerance).
    BodyVolume { feature_id: u64, body_name: String, equals_mm3: f64, tolerance_mm3: f64 },
    /// Native kernel axis aligned bounds in document coordinates (mm).
    BodyBounds { feature_id: u64, body_name: String, min_mm: [f64; 3], max_mm: [f64; 3], tolerance_mm: f64 },
    /// A cylindrical face has the specified radius and a Z-axis through the stated XY position.
    /// This does not establish that the face spans the interval or bounds a through-hole.
    CylinderAxis { feature_id: u64, body_name: String, center_xy_mm: [f64; 2], radius_mm: f64, z_mm: [f64; 2], tolerance_mm: f64 },
    /// Prove a slightly inset cylindrical volume is clear throughout the requested Z interval.
    CylinderClear { feature_id: u64, body_name: String, center_xy_mm: [f64; 2], radius_mm: f64, z_mm: [f64; 2] },
    /// Resolve exactly one body in a stable component, then check a cylindrical surface.
    /// Coordinates are in the model definition frame; no face coverage is established.
    ComponentCylinderAxis { component_id: u64, center_xy_mm: [f64; 2], radius_mm: f64, z_mm: [f64; 2], tolerance_mm: f64 },
}

/// Validate parsed values and direct API constructions.
pub fn validate_requirements(requirements: &[Requirement]) -> std::result::Result<(), String> {
    if requirements.is_empty() || requirements.len() > MAX_REQUIREMENTS {
        return Err(format!("requirements needs 1 to {MAX_REQUIREMENTS} checks"));
    }
    for (index, r) in requirements.iter().enumerate() {
        let invalid = |why: &str| Err(format!("requirement {index}: {why}"));
        match r {
            Requirement::ParameterLength { name, equals_mm, tolerance_mm } => {
                if name.trim().is_empty() || name.len() > 256 || !equals_mm.is_finite() || !tolerance_mm.is_finite() || *tolerance_mm < 0.0 {
                    return invalid("parameter name and finite expected length and nonnegative tolerance required");
                }
            }
            Requirement::BodyVolume { feature_id, body_name, equals_mm3, tolerance_mm3 } => {
                if *feature_id == 0 || body_name.trim().is_empty() || body_name.len() > 256 {
                    return invalid("invalid feature_id or body_name");
                }
                if !equals_mm3.is_finite() || *equals_mm3 <= 0.0 || !tolerance_mm3.is_finite() || *tolerance_mm3 < 0.0 {
                    return invalid("volume and tolerance must be finite; volume > 0 and tolerance >= 0");
                }
            }
            Requirement::BodyBounds { feature_id, body_name, min_mm, max_mm, tolerance_mm } => {
                if *feature_id == 0 || body_name.trim().is_empty() || body_name.len() > 256 {
                    return invalid("invalid feature_id or body_name");
                }
                if !tolerance_mm.is_finite() || *tolerance_mm < 0.0 || min_mm.iter().chain(max_mm).any(|v| !v.is_finite()) {
                    return invalid("bounds and tolerance must be finite; tolerance >= 0");
                }
                if (0..3).any(|axis| min_mm[axis] > max_mm[axis]) {
                    return invalid("each bounds minimum must be <= its maximum");
                }
            }
            Requirement::CylinderAxis { feature_id, body_name, center_xy_mm, radius_mm, z_mm, tolerance_mm } => {
                if *feature_id == 0
                    || body_name.trim().is_empty()
                    || body_name.len() > 256
                    || center_xy_mm.iter().chain(z_mm).any(|v| !v.is_finite())
                    || !radius_mm.is_finite()
                    || *radius_mm <= 0.0
                    || !tolerance_mm.is_finite()
                    || *tolerance_mm <= 0.0
                    || z_mm[0] > z_mm[1]
                {
                    return invalid("invalid cylinder axis requirement");
                }
            }
            Requirement::CylinderClear { feature_id, body_name, center_xy_mm, radius_mm, z_mm } => {
                let e=1e-3*(1.0+radius_mm);
                if *feature_id==0 || body_name.trim().is_empty() || body_name.len()>256
                    || center_xy_mm.iter().chain(z_mm).any(|v| !v.is_finite()) || !radius_mm.is_finite()
                    || *radius_mm<=2.0*e || z_mm[1]-z_mm[0]<=4.0*e {
                    return invalid("invalid cylinder clearance requirement");
                }
            }
            Requirement::ComponentCylinderAxis { component_id, center_xy_mm, radius_mm, z_mm, tolerance_mm } => {
                if *component_id == 0
                    || center_xy_mm.iter().chain(z_mm).any(|v| !v.is_finite())
                    || !radius_mm.is_finite()
                    || *radius_mm <= 0.0
                    || !tolerance_mm.is_finite()
                    || *tolerance_mm <= 0.0
                    || z_mm[0] > z_mm[1]
                {
                    return invalid("invalid component cylinder axis requirement");
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Parse strict JSON requirements. Empty lists and unknown kinds/fields are refused.
pub fn parse_requirements(value: &Value) -> std::result::Result<Vec<Requirement>, String> {
    let values = value.as_array().ok_or_else(|| "requirements must be an array".to_string())?;
    if values.is_empty() || values.len() > MAX_REQUIREMENTS {
        return Err(format!("requirements needs 1 to {MAX_REQUIREMENTS} checks"));
    }
    let parsed: Vec<Requirement> = values
        .iter()
        .enumerate()
        .map(|(index, value)| serde_json::from_value(value.clone()).map_err(|error| format!("requirement {index}: {error}")))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    validate_requirements(&parsed)?;
    Ok(parsed)
}

fn matches_z_cylinder(origin: [f64; 3], axis: [f64; 3], radius: f64, xy: [f64; 2], expected: f64, z: [f64; 2], tol: f64) -> bool {
    if origin.iter().chain(&axis).chain(&xy).chain(&z).any(|v| !v.is_finite())
        || !radius.is_finite()
        || !expected.is_finite()
        || !tol.is_finite()
        || radius <= 0.0
        || expected <= 0.0
        || tol <= 0.0
        || z[0] > z[1]
        || (radius - expected).abs() > tol
        || axis[2].abs() < 1e-12
    {
        return false;
    }
    z.into_iter().all(|height| {
        let t = (height - origin[2]) / axis[2];
        (origin[0] + t * axis[0] - xy[0]).hypot(origin[1] + t * axis[1] - xy[1]) <= tol
    })
}

fn check_measured(session: &Session, index: usize, requirement: &Requirement) -> Value {
    if let Requirement::CylinderClear { feature_id, body_name, center_xy_mm, radius_mm, z_mm } = requirement {
        let target=json!({"feature_id":feature_id,"body_name":body_name});
        let checked=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<bool,String> {
            if cancelled(session) { return Err("cancelled before clearance check".into()); }
            if session.doc.feature(*feature_id).is_none() { return Err("unknown feature id".into()); }
            let state=session.model.state();
            let mut matches=state.bodies.iter().filter(|b|b.feature==*feature_id && b.name==*body_name);
            let body=matches.next().ok_or_else(||"body identity not found".to_string())?;
            if matches.next().is_some() { return Err("ambiguous body identity".into()); }
            if body.body.is_mesh() { return Err("clearance proof refuses mesh bodies".into()); }
            let e=1e-3*(1.0+radius_mm); let margin=e/2.0; let radius=radius_mm-e;
            let [x,y]=*center_xy_mm;
            let mid=cad_values::Vec3::new(x,y,(z_mm[0]+z_mm[1])*0.5);
            let top=cad_values::Vec3::new(x,y,z_mm[0]);
            let bottom=cad_values::Vec3::new(x,y,z_mm[1]);
            if !matches!(body.body.classify_point(mid), Ok(solidcraft_kernel::PointClass::Outside)) { return Ok(false); }
            Ok(body.body.faces_clear_of_cylinder(top,bottom,radius,margin))
        }));
        return match checked {
            Ok(Ok(true))=>json!({"index":index,"kind":"cylinder_clear","target":target,"passed":true,"limitation":"proves an inset cylindrical core clear; not dimensional tolerance or fastener fit"}),
            Ok(Ok(false))=>json!({"index":index,"kind":"cylinder_clear","target":target,"passed":false,"error":"cylindrical core not proven clear"}),
            Ok(Err(error))=>json!({"index":index,"kind":"cylinder_clear","target":target,"passed":false,"error":error}),
            Err(_)=>json!({"index":index,"kind":"cylinder_clear","target":target,"passed":false,"error":"kernel clearance check panicked"}),
        };
    }
    if let Requirement::ComponentCylinderAxis { component_id, center_xy_mm, radius_mm, z_mm, tolerance_mm } = requirement {
        let state = session.model.state();
        let mut bodies = state.bodies.iter().filter(|b| b.component == *component_id);
        let Some(body) = bodies.next() else {
            return json!({"index":index,"kind":"component_cylinder_axis","component_id":component_id,"passed":false,"error":"component has no evaluated body"});
        };
        if bodies.next().is_some() {
            return json!({"index":index,"kind":"component_cylinder_axis","component_id":component_id,"passed":false,"error":"component has multiple evaluated bodies"});
        }
        let resolved = Requirement::CylinderAxis {
            feature_id: body.feature,
            body_name: body.name.clone(),
            center_xy_mm: *center_xy_mm,
            radius_mm: *radius_mm,
            z_mm: *z_mm,
            tolerance_mm: *tolerance_mm,
        };
        let mut check = check_measured(session, index, &resolved);
        if let Some(object) = check.as_object_mut() {
            object.insert("kind".into(), json!("component_cylinder_axis"));
            object.insert("component_id".into(), json!(component_id));
        }
        return check;
    }
    if let Requirement::CylinderAxis { feature_id, body_name, center_xy_mm, radius_mm, z_mm, tolerance_mm } = requirement {
        let target = json!({"feature_id": feature_id, "body_name": body_name});
        let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<bool, String> {
            if cancelled(session) {
                return Err("cancelled before topology check".into());
            }
            if session.doc.feature(*feature_id).is_none() {
                return Err("unknown feature id".into());
            }
            let state = session.model.state();
            let mut matches = state.bodies.iter().filter(|b| b.feature == *feature_id && b.name == *body_name);
            let body = matches.next().ok_or_else(|| "body identity not found".to_string())?;
            if matches.next().is_some() {
                return Err("ambiguous body identity".into());
            }
            if body.body.is_mesh() {
                return Err("exact cylinder requirement refuses mesh bodies".into());
            }
            let mut found = false;
            for face in 0..body.body.face_count() {
                if cancelled(session) {
                    return Err("cancelled during topology check".into());
                }
                if let Some(solidcraft_kernel::FaceSurface::Cylinder { origin, axis, radius }) = solidcraft_kernel::face_surface(&body.body, face) {
                    let axis = axis.vec();
                    if matches_z_cylinder(
                        [origin.x, origin.y, origin.z],
                        [axis.x, axis.y, axis.z],
                        radius,
                        *center_xy_mm,
                        *radius_mm,
                        *z_mm,
                        *tolerance_mm,
                    ) {
                        found = true;
                        break;
                    }
                }
            }
            Ok(found)
        }));
        return match found {
            Ok(Ok(true)) => {
                json!({"index":index,"kind":"cylinder_axis","target":target,"passed":true,"limitation":"surface only; face extent and through-hole not checked"})
            }
            Ok(Ok(false)) => {
                json!({"index":index,"kind":"cylinder_axis","target":target,"passed":false,"error":"no cylindrical face matched axis and radius"})
            }
            Ok(Err(error)) => {
                json!({"index":index,"kind":"cylinder_axis","target":target,"passed":false,"error":error})
            }
            Err(_) => {
                json!({"index":index,"kind":"cylinder_axis","target":target,"passed":false,"error":"kernel topology check panicked"})
            }
        };
    }
    let (feature_id, body_name) = match requirement {
        Requirement::BodyVolume { feature_id, body_name, .. } | Requirement::BodyBounds { feature_id, body_name, .. } => {
            (*feature_id, body_name.as_str())
        }
        _ => unreachable!(),
    };
    let target = || json!({"feature_id": feature_id, "body_name": body_name});
    let measured = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> std::result::Result<_, String> {
        if cancelled(session) {
            return Err("cancelled before measurement".into());
        }
        if session.doc.feature(feature_id).is_none() {
            return Err(format!("unknown feature id {feature_id}"));
        }
        let state = session.model.state();
        let mut bodies = state.bodies.iter().filter(|b| b.feature == feature_id && b.name == body_name);
        let body = bodies.next().ok_or_else(|| format!("no model body named {body_name:?} from feature {feature_id}"))?;
        if bodies.next().is_some() {
            return Err(format!("ambiguous body {body_name:?} from feature {feature_id}"));
        }
        if body.body.is_mesh() {
            return Err("exact body requirement refuses mesh bodies".into());
        }
        let m = body.measure().map_err(|e| format!("kernel measurement failed: {e}"))?;
        if cancelled(session) {
            return Err("cancelled during measurement".into());
        }
        let min = [m.bbox.min.x, m.bbox.min.y, m.bbox.min.z];
        let max = [m.bbox.max.x, m.bbox.max.y, m.bbox.max.z];
        if !m.volume.is_finite() || !m.area.is_finite() || min.iter().chain(&max).any(|v| !v.is_finite()) || m.bbox.is_empty() {
            return Err("kernel returned nonfinite or empty measure".into());
        }
        Ok((m.volume, min, max, m.measured_by, m.notes))
    }));
    let kind = match requirement {
        Requirement::BodyVolume { .. } => "body_volume",
        _ => "body_bounds",
    };
    let measured = match measured {
        Ok(Ok(m)) => m,
        Ok(Err(error)) => {
            return json!({"index":index,"kind":kind,"target":target(),"passed":false,"error":error});
        }
        Err(_) => {
            return json!({"index":index,"kind":kind,"target":target(),"passed":false,"error":"kernel measurement panicked"});
        }
    };
    let (volume, min, max, measured_by, notes) = measured;
    match requirement {
        Requirement::BodyVolume { equals_mm3, tolerance_mm3, .. } => {
            let Some(error_mm3) = absolute_error(volume, *equals_mm3) else {
                return json!({"index":index,"kind":kind,"target":target(),"expected_mm3":equals_mm3,"actual_mm3":volume,"tolerance_mm3":tolerance_mm3,"measured_by":measured_by,"notes":notes,"passed":false,"error":"volume comparison overflowed"});
            };
            json!({"index":index,"kind":kind,"target":target(),"expected_mm3":equals_mm3,"actual_mm3":volume,"absolute_error_mm3":error_mm3,"tolerance_mm3":tolerance_mm3,"measured_by":measured_by,"notes":notes,"passed":error_mm3 <= *tolerance_mm3})
        }
        Requirement::BodyBounds { min_mm: expected_min, max_mm: expected_max, tolerance_mm, .. } => {
            let errors = [0, 1, 2]
                .map(|i| absolute_error(min[i], expected_min[i]))
                .into_iter()
                .chain([0, 1, 2].map(|i| absolute_error(max[i], expected_max[i])))
                .collect::<Vec<_>>();
            if errors.iter().any(Option::is_none) {
                return json!({"index":index,"kind":kind,"target":target(),"expected_min_mm":expected_min,"expected_max_mm":expected_max,"actual_min_mm":min,"actual_max_mm":max,"tolerance_mm":tolerance_mm,"measured_by":measured_by,"notes":notes,"passed":false,"error":"bounds comparison overflowed"});
            }
            let errors = errors.into_iter().flatten().collect::<Vec<_>>();
            let max_error_mm = errors.iter().copied().fold(0.0_f64, f64::max);
            json!({"index":index,"kind":kind,"target":target(),"expected_min_mm":expected_min,"expected_max_mm":expected_max,"actual_min_mm":min,"actual_max_mm":max,"coordinate_errors_mm":errors,"max_error_mm":max_error_mm,"tolerance_mm":tolerance_mm,"measured_by":measured_by,"notes":notes,"passed":max_error_mm <= *tolerance_mm})
        }
        _ => unreachable!(),
    }
}

fn allowed(id: &str) -> bool {
    matches!(id, "parameters.add" | "parameters.change" | "solid.box" | "solid.cylinder" | "solid.shell" | "gear.edit")
}

fn cancelled(session: &Session) -> bool {
    session.stop_token().is_stopped() || solidcraft_doc::progress::cancelled()
}

fn absolute_error(actual: f64, expected: f64) -> Option<f64> {
    let error = (actual - expected).abs();
    error.is_finite().then_some(error)
}

/// Execute a validated sequence in one exclusive borrow of the authoritative session.
///
/// Every episode must include at least one typed requirement. A count or geometric match is a
/// deterministic model check, not physical certification or proof of unrequested properties.
/// Inputs and results may contain private design data; the caller controls receipt storage.
pub fn execute(session: &mut Session, document: &str, revision: u64, steps: &[Value], requirements: &[Requirement]) -> Value {
    execute_inner(session, document, revision, steps, requirements, None)
}

const GRAPH_METADATA_KEY: &str = "org.solidcraft.engineering";

fn execute_inner(
    session: &mut Session,
    document: &str,
    revision: u64,
    steps: &[Value],
    requirements: &[Requirement],
    graph_record: Option<&Value>,
) -> Value {
    let clock = timing::Clock::start();
    let start = session.design_revision();
    let reject = |session: &mut Session, reason: String| {
        json!({"version": 1, "status": "refused", "document": document,
        "base_revision": revision, "result_revision": session.design_revision(), "reason": reason, "steps": [], "elapsed_ms": timing::round_ms(clock.ms())})
    };
    if session.document_id != document || start != revision {
        return reject(session, "document identity or revision changed".into());
    }
    if session.live_links.is_some() || session.live_drag_open() || session.deferred_dirty {
        return reject(session, "finish live or deferred edits before running an engineering episode".into());
    }
    if session.provisional {
        return reject(session, "provisional models are display-only until authoritative evaluation finishes".into());
    }
    if session.active_sketch.is_some() || session.active_sheet_sketch.is_some() || session.open_drawing.is_some() || session.forms_prototype.is_some()
    {
        return reject(session, "close active sketch, drawing, or Form editors before an engineering episode".into());
    }
    if session.validation() == solidcraft_kernel::Validation::Off {
        return reject(session, "engineering episodes require feature validation to be enabled".into());
    }
    if steps.is_empty() || steps.len() > MAX_STEPS {
        return reject(session, format!("episode needs 1 to {MAX_STEPS} steps"));
    }
    if requirements.is_empty() || requirements.len() > MAX_REQUIREMENTS {
        return reject(session, format!("requirements needs 1 to {MAX_REQUIREMENTS} checks"));
    }
    if let Err(error) = validate_requirements(requirements) {
        return reject(session, error);
    }
    for (index, step) in steps.iter().enumerate() {
        let id = step.get("command").and_then(Value::as_str).unwrap_or_default();
        if !allowed(id) {
            return reject(session, format!("step {index}: command {id:?} is not admitted to verified episodes"));
        }
        // Component creation changes session context beyond the reviewed primitive path.
        // Keep it out until its rollback and history behavior are independently verified.
        if id == "solid.cylinder" {
            let params = step.get("params").unwrap_or(&Value::Null);
            let new_component = params.get("new_component").and_then(Value::as_bool) == Some(true)
                || params.get("operation").and_then(Value::as_str).is_some_and(solidcraft_doc::Operation::names_new_component);
            if new_component {
                return reject(session, format!("step {index}: cylinder component creation is not admitted to verified episodes"));
            }
        }
    }
    if let Some(failure) = batch_preflight::check(steps, ParamCheck::Strict, &[]) {
        return reject(session, format!("step {}: {}", failure.index, failure.error));
    }
    // `Session::set_validation` leaves existing results as they are; refresh performs
    // session-managed evaluation and joint updates under the selected mode.
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.refresh())).is_err() {
        return reject(session, "baseline session refresh panicked".into());
    }
    if session.document_id != document || session.design_revision() != revision {
        return json!({"version": 1, "status": "refused", "document": document,
            "base_revision": revision, "result_revision": session.design_revision(),
            "reason": "document changed while refreshing the baseline", "steps": [],
            "elapsed_ms": timing::round_ms(clock.ms())});
    }
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.settle_feature_checks(true))).is_err() {
        return reject(session, "baseline feature checks panicked".into());
    }
    if cancelled(session) || session.model.is_stale() || session.model.checking_features() || session.model.has_pending_import_checks() {
        return reject(session, "baseline is cancelled, stale, or has pending checks".into());
    }
    if session.model.results.iter().any(|r| r.error.is_some()) || !session.model.param_errors.is_empty() {
        return reject(session, "baseline contains failing features or parameters".into());
    }
    let before = batch_failing::Before::read(session);
    let before_doc = session.doc.clone();
    let original_undo = session.undo.clone();
    let mut episode_snapshot = Snapshot::of(session, "Engineering episode");
    let checkpoint = session.checkpoint();
    let mut results = Vec::with_capacity(steps.len());
    let mut error = None;
    let mut grouped_steps = 0usize;
    for (index, step) in steps.iter().enumerate() {
        let id = step["command"].as_str().unwrap_or_default();
        let command_before_doc = session.doc.clone();
        let (result, elapsed) = timing::time(false, || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.execute(id, step.get("params").unwrap_or(&Value::Null))))
                .unwrap_or_else(|_| Err(crate::EngineError::Other("command panicked".into())))
        });
        match result {
            Ok(value) => {
                if !std::sync::Arc::ptr_eq(&session.doc, &command_before_doc)
                    && session.undo.last().is_some_and(|snapshot| std::sync::Arc::ptr_eq(&snapshot.doc, &command_before_doc))
                {
                    if let Some(snapshot) = session.undo.last() {
                        grouped_steps = grouped_steps.saturating_add(snapshot.steps);
                    }
                }
                results
                    .push(json!({"index": index, "command": id, "params": step.get("params"), "result": value, "ms": timing::round_ms(elapsed.ms)}));
            }
            Err(e) => {
                results.push(
                    json!({"index": index, "command": id, "params": step.get("params"), "error": e.to_string(), "ms": timing::round_ms(elapsed.ms)}),
                );
                error = Some(format!("step {index} ({id}): {e}"));
                break;
            }
        }
        if cancelled(session) {
            error = Some("episode cancelled while applying commands".into());
            break;
        }
    }
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.settle_feature_checks(true))).is_err() {
        error.get_or_insert_with(|| "candidate feature checks panicked".into());
    }
    let failing = before.newly_failing(session);
    if error.is_none()
        && (cancelled(session) || session.model.is_stale() || session.model.checking_features() || session.model.has_pending_import_checks())
    {
        error = Some("candidate is cancelled, stale, or has pending checks".into());
    }
    if error.is_none() && (!failing.is_empty() || !session.model.param_errors.is_empty()) {
        error = Some("the episode introduced failing features".into());
    }
    let mut checks = Vec::new();
    let requirements_started = error.is_none();
    if requirements_started {
        for (index, requirement) in requirements.iter().enumerate() {
            if let Requirement::ParameterLength { name, equals_mm, tolerance_mm } = requirement {
                let read = session.execute("parameters.list", &json!({}));
                let actual = read.as_ref().ok().and_then(|v| v.get("parameters")).and_then(Value::as_array).and_then(|rows| {
                    let mut found = rows.iter().filter(|p| p.get("name").and_then(Value::as_str) == Some(name.as_str()));
                    let row = found.next()?;
                    if found.next().is_some() || row.get("error").is_some_and(|v| !v.is_null()) || row.get("unit").and_then(Value::as_str) != Some("mm") { return None; }
                    row.get("value").and_then(Value::as_f64).filter(|x| x.is_finite())
                });
                let absolute_error = actual.and_then(|v| absolute_error(v, *equals_mm));
                let passed = absolute_error.is_some_and(|v| v <= *tolerance_mm);
                checks.push(json!({"index":index,"kind":"parameter_length","name":name,"expected_mm":equals_mm,"actual_mm":actual,"absolute_error_mm":absolute_error,"tolerance_mm":tolerance_mm,"passed":passed}));
                if !passed { error = Some(format!("requirement {index} (parameter_length) failed or parameter missing, invalid, or not length")); break; }
                continue;
            }
            if matches!(
                requirement,
                Requirement::BodyVolume { .. }
                    | Requirement::BodyBounds { .. }
                    | Requirement::CylinderAxis { .. }
                    | Requirement::CylinderClear { .. }
                    | Requirement::ComponentCylinderAxis { .. }
            ) {
                let check = check_measured(session, index, requirement);
                let passed = check["passed"] == true;
                if !passed {
                    let detail = if let Some(reason) = check.get("error").and_then(Value::as_str) {
                        reason.to_string()
                    } else if check["kind"] == "body_volume" {
                        format!("absolute error {} mm³ exceeds tolerance {} mm³", check["absolute_error_mm3"], check["tolerance_mm3"])
                    } else {
                        format!("maximum coordinate error {} mm exceeds tolerance {} mm", check["max_error_mm"], check["tolerance_mm"])
                    };
                    error = Some(format!("requirement {index} ({}): {detail}", check["kind"]));
                }
                checks.push(check);
                if error.is_some() {
                    break;
                }
                continue;
            }
            let (kind, expected, actual) = match requirement {
                Requirement::BodyCount { equals } => ("body_count", *equals, session.model.state().bodies.len()),
                Requirement::FeatureCount { equals } => ("feature_count", *equals, session.doc.features.len()),
                _ => unreachable!(),
            };
            let passed = actual == expected;
            checks.push(json!({"index": index, "kind": kind, "expected": expected, "actual": actual, "passed": passed}));
            if !passed {
                error = Some(format!("requirement {index} ({kind}) expected {expected}, got {actual}"));
                break;
            }
            if cancelled(session) {
                error = Some("episode cancelled while checking requirements".into());
                break;
            }
        }
    }
    // Persist the graph definition after native checks and before dropping the CAD checkpoint.
    // It deliberately carries no reusable pass status: reopen/direct edits require revalidation.
    if error.is_none()
        && let Some(graph) = graph_record
    {
        let before_metadata = session.doc.clone();
        let params = json!({"values": {(GRAPH_METADATA_KEY): graph}});
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.execute("document.metadata.set", &params)))
            .unwrap_or_else(|_| Err(crate::EngineError::Other("engineering metadata command panicked".into())));
        match result {
            Ok(_) if session.doc.metadata.0.get(GRAPH_METADATA_KEY) == Some(graph) => {
                if !std::sync::Arc::ptr_eq(&session.doc, &before_metadata)
                    && let Some(snapshot) = session.undo.last().filter(|s| std::sync::Arc::ptr_eq(&s.doc, &before_metadata))
                {
                    grouped_steps = grouped_steps.saturating_add(snapshot.steps);
                }
            }
            Ok(_) => error = Some("engineering metadata was not stored".into()),
            Err(e) => error = Some(format!("engineering metadata: {e}")),
        }
    }
    if error.is_none() && cancelled(session) {
        error = Some("episode cancelled before commit".into());
    }
    let (status, restore_error) = if error.is_some() {
        let restoration = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| session.restore_checkpoint(checkpoint)))
            .unwrap_or_else(|_| Err(crate::EngineError::Other("checkpoint restoration panicked".into())));
        match restoration {
            Ok(())
                if std::sync::Arc::ptr_eq(&session.doc, &before_doc)
                    && !session.model.is_stale()
                    && !session.model.checking_features()
                    && !session.model.has_pending_import_checks() =>
            {
                ("rolled_back", None)
            }
            Ok(()) => ("restore_failed", Some("checkpoint restored but document or model freshness could not be verified".into())),
            Err(e) => ("restore_failed", Some(e.to_string())),
        }
    } else {
        session.drop_checkpoint(checkpoint);
        // Match the multi-command transaction rule in `ComputedCommands::coalesce_undo`, while
        // avoiding the ordinary history cap evicting the first episode snapshot mid-transaction.
        session.undo = original_undo;
        if grouped_steps > 0 {
            episode_snapshot.steps = grouped_steps;
            session.undo.push(episode_snapshot);
            session.trim_undo_history();
        }
        ("committed", None)
    };
    let all_requirements_checked = checks.len() == requirements.len();
    json!({"version": 1, "status": status, "document": document, "base_revision": start,
        "result_revision": session.design_revision(), "steps": results, "failing": failing,
        "reason": error, "restore_error": restore_error, "checks": checks,
        "requirements_checked": all_requirements_checked, "requirement_count": requirements.len(),
        "feature_validation_mode": session.validation().id(),
        "validation_coverage": "baseline refreshed through Session and candidate feature checks settled in the declared mode; listed requirements only; not physical certification",
        "training_eligible": false, "rollback_scope": "document and history; selection is cleared on restore", "elapsed_ms": timing::round_ms(clock.ms())})
}

/// Encode only a validated detached candidate; persisted status is always not_run.
fn encode_shaft_record(candidate: &crate::engineering_graph::Candidate, binding: &crate::engineering_graph_binding::ShaftBinding) -> Value {
    use crate::engineering_graph::{Operation, Unit};
    let nodes: Vec<Value> = candidate
        .graph()
        .definition()
        .into_iter()
        .map(|(id, op)| {
            let operation = match op {
                Operation::Input(q) => json!({"kind":"input","value":q.value,"unit":match q.unit {
                Unit::Newton => "newton", Unit::Metre => "metre", Unit::Pascal => "pascal", Unit::Ratio => "ratio"}}),
                Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio } => {
                    json!({"kind":"shaft_diameter","load":load,"length":length,"modulus":modulus,"deflection":deflection,"bore_ratio":bore_ratio})
                }
                Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio } => {
                    json!({"kind":"supported_shaft_diameter","load":load,"length":length,"modulus":modulus,"deflection":deflection,"bore_ratio":bore_ratio})
                }
                Operation::Scale { source, factor } => json!({"kind":"scale","source":source,"factor":factor}),
                Operation::MultiplyRatio { source, ratio } => json!({"kind":"multiply_ratio","source":source,"ratio":ratio}),
            };
            json!({"id":id,"operation":operation})
        })
        .collect();
    json!({"schema_version":1,"graph_revision":candidate.graph().revision(),"nodes":nodes,
        "required_checks":candidate.graph().required_checks(),
        "binding":{"diameter_node":binding.diameter_node,"bore_node":binding.bore_node,"bore_ratio_node":binding.bore_ratio_node,
            "length_node":binding.length_node,"analysis_span_node":binding.analysis_span_node,"feature_id":binding.feature_id,"body_name":binding.body_name,"origin_mm":binding.origin_mm,
            "bounds_tolerance_mm":binding.bounds_tolerance_mm,"volume_tolerance_mm3":binding.volume_tolerance_mm3,
            "envelopes":binding.envelopes.iter().map(|e| json!({"feature_id":e.feature_id,"body_name":e.body_name,"radial_offset_mm":e.radial_offset_mm,"z_offset_mm":e.z_offset_mm,"height_mm":e.height_mm,"tolerance_mm":e.tolerance_mm,"bore":e.bore.as_ref().map(|b|json!({"inner_radial_offset_mm":b.inner_radial_offset_mm,"volume_tolerance_mm3":b.volume_tolerance_mm3}))})).collect::<Vec<Value>>(),
            "torsion":binding.torsion.as_ref().map(|t| json!({"torque_nm":t.torque_nm,"shear_modulus_pa":t.shear_modulus_pa,"allowable_shear_pa":t.allowable_shear_pa,"max_twist_rad":t.max_twist_rad})),
            "supports":binding.supports.as_ref().map(|x| json!({"first_feature_id":x.first_feature_id,"second_feature_id":x.second_feature_id,"load_z_offset_mm":x.load_z_offset_mm,"tolerance_mm":x.tolerance_mm})),
            "strength":binding.strength.as_ref().map(|s|json!({"yield_strength_pa":s.yield_strength_pa,"required_safety_factor":s.required_safety_factor,"torque_nm":s.torque_nm})),
            "bearing_life":binding.bearing_life.as_ref().map(|x| json!({"kind":match x.kind { crate::engineering_bearing::BearingKind::Ball=>"ball", crate::engineering_bearing::BearingKind::Roller=>"roller" },"first_dynamic_rating_n":x.first_dynamic_rating_n,"second_dynamic_rating_n":x.second_dynamic_rating_n,"speed_rpm":x.speed_rpm,"required_life_hours":x.required_life_hours})),
            "gear":binding.gear.as_ref().map(|g| json!({"component_id":g.component_id,"radial_clearance_mm":g.radial_clearance_mm,"face_width_mm":g.face_width_mm,"tolerance_mm":g.tolerance_mm,"fit":g.fit.as_ref().map(|f|json!({"shaft_lower_deviation_mm":f.shaft_lower_deviation_mm,"shaft_upper_deviation_mm":f.shaft_upper_deviation_mm,"bore_lower_deviation_mm":f.bore_lower_deviation_mm,"bore_upper_deviation_mm":f.bore_upper_deviation_mm,"min_diametral_clearance_mm":f.min_diametral_clearance_mm,"max_diametral_clearance_mm":f.max_diametral_clearance_mm}))})),
            "mounting":binding.mounting.as_ref().map(|m|json!({"feature_id":m.feature_id,"body_name":m.body_name,"corner_xy_mm":m.corner_xy_mm,"length_mm":m.length_mm,"width_mm":m.width_mm,"z_offset_mm":m.z_offset_mm,"thickness_mm":m.thickness_mm,"clearance_offset_mm":m.clearance_offset_mm,"holes":m.holes.iter().map(|h|json!({"center_xy_mm":h.center_xy_mm,"radius_mm":h.radius_mm})).collect::<Vec<Value>>(),"tolerance_mm":m.tolerance_mm,"volume_tolerance_mm3":m.volume_tolerance_mm3}))},
        "verification_status":"not_run","reason":"revalidate against the current document after loading or editing"})
}

/// Describe the analytical model without claiming its assumptions are physically verified.
fn shaft_model_scope(candidate: &crate::engineering_graph::Candidate, binding: &crate::engineering_graph_binding::ShaftBinding) -> Value {
    use crate::engineering_graph::Operation;
    let operation = candidate.graph().definition().into_iter().find(|(id, _)| id == &binding.diameter_node);
    match operation.map(|(_, op)| op) {
        Some(Operation::SupportedShaftDiameter { .. }) => {
            json!({"model":"euler_bernoulli_simply_supported_center_point_load", "assumptions_status":"unknown", "assumptions":["constant circular hollow section", "linear elastic material", "ideal simple supports", "single transverse point load at midspan", "small deflection"], "not_checked":["actual support locations and stiffness", "actual load location and distribution", "strength", "fatigue", "bearing life", "shear deformation", "dynamic behavior"]})
        }
        Some(Operation::ShaftDiameter { .. }) => {
            json!({"model":"euler_bernoulli_cantilever_end_point_load", "assumptions_status":"unknown", "assumptions":["constant circular hollow section", "linear elastic material", "ideal fixed support", "single transverse end point load", "small deflection"], "not_checked":["actual support restraint", "actual load location and distribution", "strength", "fatigue", "bearing life", "shear deformation", "dynamic behavior"]})
        }
        _ => json!({"model":"unknown", "assumptions_status":"unknown"}),
    }
}

fn gear_fit_receipt(fit: crate::engineering_fit::FitScreen) -> Value {
    json!({"status":"conditional_pass", "diametral_clearance_mm":{"min":fit.diametral_mm.min_mm,"max":fit.diametral_mm.max_mm},
        "radial_clearance_mm":{"min":fit.radial_mm.min_mm,"max":fit.radial_mm.max_mm},
        "scope":"worst-case declared size limits only; input tolerances and physical manufacture are unverified"})
}

/// Preliminary geometric requirements only; no material, tolerance or capability is inferred.
fn preliminary_shaft_manufacturing(prepared: &crate::engineering_graph_binding::PreparedShaftChecks, document_revision: u64) -> Value {
    use crate::engineering_capability::{CapabilityGraph, Supply};
    let required = ["round_stock", "turning_machine", "turning_tooling_and_workholding", "dimensional_inspection"];
    let mut nodes = vec![("candidate_turned_blank".into(), Supply::Make(required.iter().map(|id| (*id).to_string()).collect()))];
    nodes.extend(required.iter().map(|id| ((*id).to_string(), Supply::Unknown)));
    let capability_screen = match CapabilityGraph::new(nodes) {
        Ok(graph) => {
            let result = graph.assess("candidate_turned_blank");
            json!({"status":"unknown", "candidate_route":"turned blank only", "missing":result.missing,
                "declared_ready_with_purchases":result.declared_ready_with_purchases, "declared_internal_closure":result.declared_internal_closure,
                "note":"No actual factory capabilities have been supplied or verified."})
        }
        Err(error) => json!({"status":"unknown","error":error}),
    };
    json!({"status":"unknown", "document_revision":document_revision, "capability_screen":capability_screen,
        "assumptions":["round stock parallel to the shaft axis", "nominal external envelope only"],
        "round_stock_geometric_minimum":{"diameter_mm":prepared.outer_diameter_mm(),"length_mm":prepared.length_mm(),"allowances":"unknown"},
        "inspection":{"outside_diameter_nominal_mm":prepared.outer_diameter_mm(),"bore_diameter_nominal_mm":prepared.bore_diameter_mm(),"length_nominal_mm":prepared.length_mm(),"acceptance_tolerances":"unknown","method":"unknown","status":"not_run"},
        "unresolved":["material", "manufacturing stock allowance", "tolerances and surface finish", "machine and tooling capability", "process route and workholding", "inspection method and uncertainty"]})
}

/// Screen one possible turned-blank route against caller declarations. This does not verify
/// capacity, tolerance, machine condition, provenance, tooling or actual manufacturing.
fn screen_declared_shaft_factory(value: &Value, revision: u64) -> Result<Value, String> {
    use crate::engineering_capability::{CapabilityGraph, Supply};
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Factory {
        nodes: Vec<Node>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Node {
        id: String,
        supply: WireSupply,
    }
    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
    enum WireSupply {
        Available,
        Purchased,
        Unknown,
        Make { requires: Vec<String> },
    }
    let factory: Factory = serde_json::from_value(value.clone()).map_err(|e| format!("invalid factory declaration: {e}"))?;
    if factory.nodes.len() > 9999 {
        return Err("too many capability nodes".into());
    }
    let mut nodes = Vec::with_capacity(factory.nodes.len() + 1);
    for node in factory.nodes {
        if node.id == "candidate_turned_blank" {
            return Err("candidate route target is reserved".into());
        }
        let supply = match node.supply {
            WireSupply::Available => Supply::Available,
            WireSupply::Purchased => Supply::Purchased,
            WireSupply::Unknown => Supply::Unknown,
            WireSupply::Make { requires } => Supply::Make(requires),
        };
        nodes.push((node.id, supply));
    }
    nodes.push((
        "candidate_turned_blank".into(),
        Supply::Make(
            ["round_stock", "turning_machine", "turning_tooling_and_workholding", "dimensional_inspection"]
                .iter()
                .map(|id| (*id).to_string())
                .collect(),
        ),
    ));
    let result = CapabilityGraph::new(nodes)?.assess("candidate_turned_blank");
    Ok(json!({"status":"unknown","document_revision":revision,"candidate_route":"turned blank only",
        "declared_ready_with_purchases":result.declared_ready_with_purchases, "declared_internal_closure":result.declared_internal_closure,
        "missing":result.missing,"purchased":result.purchased,"cycles":result.cycles,
        "note":"Caller declarations are unverified; no geometry envelope, accuracy, material, tooling, inspection or real-world capability has been validated."}))
}

/// Revalidate the current shaft first, then screen a declared factory without editing the document.
pub fn assess_shaft_factory(session: &mut Session, document: &str, revision: u64, factory: &Value) -> Value {
    let screen = match screen_declared_shaft_factory(factory, revision) {
        Ok(value) => value,
        Err(reason) => {
            return json!({"status":"unknown","document":document,"revision":revision,"reason":reason});
        }
    };
    let mut receipt = revalidate_saved_shaft(session, document, revision);
    if receipt["status"] == "pass"
        && let Some(object) = receipt.as_object_mut()
    {
        object.insert("declared_factory_screen".into(), screen);
    }
    receipt
}

/// Run measured checks and persist the validated graph definition in the same CAD checkpoint.
/// The stored definition is unverified on read; revalidate graph and native geometry on reopen
/// or after any direct edit. Bounds and volume alone do not prove bore topology or physical fitness.
pub fn execute_shaft_candidate(
    session: &mut Session,
    document: &str,
    revision: u64,
    steps: &[Value],
    candidate: &crate::engineering_graph::Candidate,
    binding: &crate::engineering_graph_binding::ShaftBinding,
) -> Value {
    let prepared = match crate::engineering_graph_binding::prepare_shaft_checks(candidate, binding) {
        Ok(prepared) => prepared,
        Err(reason) => {
            return json!({"version":1,"status":"refused","document":document,
            "base_revision":revision,"result_revision":session.design_revision(),"reason":reason});
        }
    };
    let graph = encode_shaft_record(candidate, binding);
    let mut receipt = execute_inner(session, document, revision, steps, prepared.requirements(), Some(&graph));
    if let Some(object) = receipt.as_object_mut() {
        let stored = object.get("status") == Some(&json!("committed"));
        if stored && let Some(revision) = object.get("result_revision").and_then(Value::as_u64) {
            object.insert("manufacturing_requirements".into(), preliminary_shaft_manufacturing(&prepared, revision));
            if let Some(fit) = prepared.gear_fit() {
                object.insert("gear_fit_screen".into(), gear_fit_receipt(fit));
            }
        }
        object.insert("shaft_model".into(), shaft_model_scope(candidate, binding));
        if let Some(s)=prepared.strength() { object.insert("strength_screen".into(),json!({"status":"conditional_pass","bending_stress_pa":s.bending_stress_pa,"torsional_shear_pa":s.torsional_shear_pa,"von_mises_pa":s.von_mises_pa,"allowable_von_mises_pa":s.allowable_von_mises_pa,"scope":"ideal static centered load and uniform circular shaft; supplied yield, torque, stress concentrations and fatigue unverified"})); }
        if let Some(t) = prepared.torsion() {
            object.insert("torsion_screen".into(), json!({"status":"pass","maximum_shear_pa":t.maximum_shear_pa,"twist_rad":t.twist_rad,"scope":"ideal torsion only; supplied limits and assumptions unverified"}));
        }
        if let Some(life) = prepared.bearing_life() {
            object.insert("bearing_life_screen".into(), json!({"status":"pass", "first_hours":life[0].basic_life_hours,"second_hours":life[1].basic_life_hours,"scope":"basic L10; centered radial-only F/2 loads and supplied ratings, speed and assumptions unverified"}));
        }
        object.insert("engineering_graph_persisted".into(), json!(stored));
        object.insert("engineering_graph_revision".into(), json!(candidate.graph().revision()));
        object.insert(
            "shaft_check_scope".into(),
            json!("declared beam-model arithmetic and native bounds/volume only; no bore topology or physical validation"),
        );
    }
    receipt
}

/// Reconstruct the saved definition through Graph::new. No persisted pass is trusted.
fn decode_saved_shaft(value: &Value) -> Result<(crate::engineering_graph::Candidate, crate::engineering_graph_binding::ShaftBinding), String> {
    use crate::engineering_graph::{Graph, Operation, Quantity, Unit};
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Saved {
        schema_version: u64,
        graph_revision: u64,
        nodes: Vec<Node>,
        required_checks: Vec<String>,
        binding: WireBinding,
        verification_status: String,
        reason: String,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireBinding {
        diameter_node: String,
        bore_node: String,
        bore_ratio_node: String,
        length_node: String,
        #[serde(default)]
        analysis_span_node: Option<String>,
        feature_id: u64,
        body_name: String,
        origin_mm: [f64; 3],
        bounds_tolerance_mm: f64,
        volume_tolerance_mm3: f64,
        #[serde(default)]
        envelopes: Vec<WireEnvelope>,
        #[serde(default)]
        torsion: Option<WireTorsion>,
        #[serde(default)]
        supports: Option<WireSupports>,
        #[serde(default)]
        bearing_life: Option<WireBearingLife>,
        #[serde(default)]
        gear: Option<WireGear>,
        #[serde(default)]
        mounting: Option<WireMounting>,
        #[serde(default)]
        strength: Option<WireStrength>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireStrength { yield_strength_pa:f64, required_safety_factor:f64, torque_nm:f64 }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireMounting {
        feature_id:u64, body_name:String, corner_xy_mm:[f64;2], length_mm:f64, width_mm:f64,
        z_offset_mm:f64, thickness_mm:f64, clearance_offset_mm:f64, holes:Vec<WireMountHole>,
        tolerance_mm:f64, volume_tolerance_mm3:f64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireMountHole { center_xy_mm:[f64;2], radius_mm:f64 }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireGear {
        component_id: u64,
        radial_clearance_mm: f64,
        face_width_mm: f64,
        tolerance_mm: f64,
        #[serde(default)]
        fit: Option<WireGearFit>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireGearFit {
        shaft_lower_deviation_mm: f64,
        shaft_upper_deviation_mm: f64,
        bore_lower_deviation_mm: f64,
        bore_upper_deviation_mm: f64,
        min_diametral_clearance_mm: f64,
        max_diametral_clearance_mm: f64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireBearingLife {
        kind: String,
        first_dynamic_rating_n: f64,
        second_dynamic_rating_n: f64,
        speed_rpm: f64,
        required_life_hours: f64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireSupports {
        first_feature_id: u64,
        second_feature_id: u64,
        load_z_offset_mm: f64,
        tolerance_mm: f64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireTorsion {
        torque_nm: f64,
        shear_modulus_pa: f64,
        allowable_shear_pa: f64,
        max_twist_rad: f64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireEnvelope {
        feature_id: u64,
        body_name: String,
        radial_offset_mm: f64,
        z_offset_mm: f64,
        height_mm: f64,
        tolerance_mm: f64,
        #[serde(default)]
        bore: Option<WireEnvelopeBore>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct WireEnvelopeBore {
        inner_radial_offset_mm: f64,
        volume_tolerance_mm3: f64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Node {
        id: String,
        operation: WireOp,
    }
    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
    enum WireOp {
        Input { value: f64, unit: String },
        ShaftDiameter { load: String, length: String, modulus: String, deflection: String, bore_ratio: String },
        SupportedShaftDiameter { load: String, length: String, modulus: String, deflection: String, bore_ratio: String },
        Scale { source: String, factor: f64 },
        MultiplyRatio { source: String, ratio: String },
    }
    let saved: Saved = serde_json::from_value(value.clone()).map_err(|e| format!("invalid saved graph: {e}"))?;
    if saved.schema_version != 1 || saved.verification_status != "not_run" || saved.reason.is_empty() || saved.nodes.len() > 512 {
        return Err("unsupported graph record or persisted status".into());
    }
    // The generation is bookkeeping only; native state is independently revalidated.
    let mut nodes = Vec::with_capacity(saved.nodes.len());
    let mut first_input = None;
    for n in saved.nodes {
        let op = match n.operation {
            WireOp::Input { value, unit } => {
                let unit = match unit.as_str() {
                    "newton" => Unit::Newton,
                    "metre" => Unit::Metre,
                    "pascal" => Unit::Pascal,
                    "ratio" => Unit::Ratio,
                    _ => return Err("unknown unit".into()),
                };
                let q = Quantity::new(value, unit);
                if first_input.is_none() {
                    first_input = Some((n.id.clone(), q));
                }
                Operation::Input(q)
            }
            WireOp::ShaftDiameter { load, length, modulus, deflection, bore_ratio } => {
                Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio }
            }
            WireOp::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio } => {
                Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio }
            }
            WireOp::Scale { source, factor } => Operation::Scale { source, factor },
            WireOp::MultiplyRatio { source, ratio } => Operation::MultiplyRatio { source, ratio },
        };
        nodes.push((n.id, op));
    }
    let graph = Graph::new_at_revision(nodes, saved.required_checks, saved.graph_revision)?;
    let (input, value) = first_input.ok_or("saved graph has no input")?;
    let b = saved.binding;
    let bearing_life = match b.bearing_life {
        Some(x) => {
            let kind = match x.kind.as_str() {
                "ball" => crate::engineering_bearing::BearingKind::Ball,
                "roller" => crate::engineering_bearing::BearingKind::Roller,
                _ => return Err("invalid bearing kind".into()),
            };
            Some(crate::engineering_graph_binding::BearingPairBinding {
                kind,
                first_dynamic_rating_n: x.first_dynamic_rating_n,
                second_dynamic_rating_n: x.second_dynamic_rating_n,
                speed_rpm: x.speed_rpm,
                required_life_hours: x.required_life_hours,
            })
        }
        None => None,
    };
    let binding = crate::engineering_graph_binding::ShaftBinding {
        strength:b.strength.map(|s|crate::engineering_graph_binding::StrengthBinding {yield_strength_pa:s.yield_strength_pa,required_safety_factor:s.required_safety_factor,torque_nm:s.torque_nm}),
        mounting: b.mounting.map(|m| crate::engineering_graph_binding::MountingBinding {
            feature_id:m.feature_id,body_name:m.body_name,corner_xy_mm:m.corner_xy_mm,length_mm:m.length_mm,
            width_mm:m.width_mm,z_offset_mm:m.z_offset_mm,thickness_mm:m.thickness_mm,clearance_offset_mm:m.clearance_offset_mm,
            holes:m.holes.into_iter().map(|h|crate::engineering_graph_binding::MountHole {center_xy_mm:h.center_xy_mm,radius_mm:h.radius_mm}).collect(),
            tolerance_mm:m.tolerance_mm,volume_tolerance_mm3:m.volume_tolerance_mm3,
        }),
        gear: b.gear.map(|g| crate::engineering_graph_binding::GearBinding {
            component_id: g.component_id,
            radial_clearance_mm: g.radial_clearance_mm,
            face_width_mm: g.face_width_mm,
            tolerance_mm: g.tolerance_mm,
            fit: g.fit.map(|f| crate::engineering_graph_binding::GearFitBinding {
                shaft_lower_deviation_mm: f.shaft_lower_deviation_mm,
                shaft_upper_deviation_mm: f.shaft_upper_deviation_mm,
                bore_lower_deviation_mm: f.bore_lower_deviation_mm,
                bore_upper_deviation_mm: f.bore_upper_deviation_mm,
                min_diametral_clearance_mm: f.min_diametral_clearance_mm,
                max_diametral_clearance_mm: f.max_diametral_clearance_mm,
            }),
        }),
        diameter_node: b.diameter_node,
        bore_node: b.bore_node,
        bore_ratio_node: b.bore_ratio_node,
        length_node: b.length_node,
        analysis_span_node: b.analysis_span_node,
        bearing_life,
        feature_id: b.feature_id,
        body_name: b.body_name,
        origin_mm: b.origin_mm,
        bounds_tolerance_mm: b.bounds_tolerance_mm,
        volume_tolerance_mm3: b.volume_tolerance_mm3,
        supports: b.supports.map(|x| crate::engineering_graph_binding::SupportBinding {
            first_feature_id: x.first_feature_id,
            second_feature_id: x.second_feature_id,
            load_z_offset_mm: x.load_z_offset_mm,
            tolerance_mm: x.tolerance_mm,
        }),
        torsion: b.torsion.map(|t| crate::engineering_graph_binding::TorsionBinding {
            torque_nm: t.torque_nm,
            shear_modulus_pa: t.shear_modulus_pa,
            allowable_shear_pa: t.allowable_shear_pa,
            max_twist_rad: t.max_twist_rad,
        }),
        envelopes: b
            .envelopes
            .into_iter()
            .map(|e| crate::engineering_graph_binding::EnvelopeBinding {
                feature_id: e.feature_id,
                body_name: e.body_name,
                radial_offset_mm: e.radial_offset_mm,
                z_offset_mm: e.z_offset_mm,
                height_mm: e.height_mm,
                tolerance_mm: e.tolerance_mm,
                bore: e.bore.map(|x| crate::engineering_graph_binding::EnvelopeBore {
                    inner_radial_offset_mm: x.inner_radial_offset_mm,
                    volume_tolerance_mm3: x.volume_tolerance_mm3,
                }),
            })
            .collect(),
    };
    Ok((graph.prepare(graph.revision(), &input, value)?, binding))
}

/// Validate an untrusted graph definition without touching a document or accepting a saved pass.
pub fn validate_shaft_record(record: &Value) -> Result<(), String> {
    let (candidate, binding) = decode_saved_shaft(record)?;
    crate::engineering_graph_binding::prepare_shaft_checks(&candidate, &binding).map(|_| ())
}

/// Initialize a shaft engineering record supplied as an untrusted graph definition. The graph
/// is reconstructed and checked before any native edit; CAD and record commit together.
pub fn initialize_shaft_record(session: &mut Session, document: &str, revision: u64, record: &Value, steps: &[Value]) -> Value {
    let (candidate, binding) = match decode_saved_shaft(record) {
        Ok(value) => value,
        Err(reason) => {
            return json!({"status":"refused","document":document,"base_revision":revision,"reason":reason});
        }
    };
    execute_shaft_candidate(session, document, revision, steps, &candidate, &binding)
}

/// Revalidate the saved shaft record against this exact current document revision.
/// This is a fresh measurement, not physical certification and not a durable pass.
pub fn revalidate_saved_shaft(session: &mut Session, document: &str, revision: u64) -> Value {
    let unknown = |reason: &str| json!({"status":"unknown","reason":reason,"document":document,"requested_revision":revision});
    if session.document_id != document || session.design_revision() != revision {
        return unknown("document identity or revision changed");
    }
    if session.live_links.is_some()
        || session.live_drag_open()
        || session.deferred_dirty
        || session.active_sketch.is_some()
        || session.active_sheet_sketch.is_some()
        || session.open_drawing.is_some()
        || session.forms_prototype.is_some()
    {
        return unknown("finish live, deferred, sketch, drawing, or Form edits before revalidation");
    }
    if session.provisional
        || session.model.is_stale()
        || session.model.checking_features()
        || session.model.has_pending_import_checks()
        || cancelled(session)
        || session.validation() == solidcraft_kernel::Validation::Off
    {
        return unknown("document is provisional, stale, cancelled, unchecked, or validation is disabled");
    }
    if session.model.results.iter().any(|r| r.error.is_some()) || !session.model.param_errors.is_empty() {
        return unknown("document contains failing features or parameters");
    }
    let Some(record) = session.doc.metadata.0.get(GRAPH_METADATA_KEY) else {
        return unknown("no saved engineering graph");
    };
    let (candidate, binding) = match decode_saved_shaft(record) {
        Ok(v) => v,
        Err(e) => return unknown(&e),
    };
    let prepared = match crate::engineering_graph_binding::prepare_shaft_checks(&candidate, &binding) {
        Ok(v) => v,
        Err(e) => return unknown(&e),
    };
    let checks: Vec<Value> = prepared.requirements().iter().enumerate().map(|(i, r)| check_measured(session, i, r)).collect();
    if session.design_revision() != revision || cancelled(session) {
        return unknown("document changed or validation cancelled during measurement");
    }
    let unavailable = checks.iter().any(|check| check.get("error").is_some());
    let passed = checks.iter().all(|check| check["passed"] == true);
    let mut receipt = json!({"status": if unavailable {"unknown"} else if passed {"pass"} else {"fail"}, "document":document,"revision":revision,"checks":checks,
        "scope":"declared beam-model arithmetic and native bounds/volume only; no bore topology or physical certification", "durable_pass":false});
    if passed
        && !unavailable
        && let Some(object) = receipt.as_object_mut()
    {
        object.insert("shaft_model".into(), shaft_model_scope(&candidate, &binding));
        if let Some(s)=prepared.strength() { object.insert("strength_screen".into(),json!({"status":"conditional_pass","bending_stress_pa":s.bending_stress_pa,"torsional_shear_pa":s.torsional_shear_pa,"von_mises_pa":s.von_mises_pa,"allowable_von_mises_pa":s.allowable_von_mises_pa,"scope":"ideal static centered load and uniform circular shaft; supplied yield, torque, stress concentrations and fatigue unverified"})); }
        if let Some(life) = prepared.bearing_life() {
            object.insert("bearing_life_screen".into(), json!({"status":"pass", "first_hours":life[0].basic_life_hours,"second_hours":life[1].basic_life_hours,"scope":"basic L10; centered radial-only F/2 loads and supplied ratings, speed and assumptions unverified"}));
        }
        if let Some(t) = prepared.torsion() {
            object.insert("torsion_screen".into(), json!({"status":"pass","maximum_shear_pa":t.maximum_shear_pa,"twist_rad":t.twist_rad,"scope":"ideal torsion only; supplied limits and assumptions unverified"}));
        }
        object.insert("manufacturing_requirements".into(), preliminary_shaft_manufacturing(&prepared, revision));
        if let Some(fit) = prepared.gear_fit() {
            object.insert("gear_fit_screen".into(), gear_fit_receipt(fit));
        }
    }
    receipt
}

/// Screen independent loads against a revalidated saved supported-shaft model. These are
/// numerical screens only: no candidates, gear changes, geometry checks or physical approval.
pub fn screen_saved_shaft_loads(session: &mut Session, document: &str, revision: u64, load_node: &str, values: &Value) -> Value {
    let refused = |reason: &str| json!({"status":"refused","document":document,"revision":revision,"reason":reason});
    let Some(items) = values.as_array() else {
        return refused("loads_newton must be an array");
    };
    if items.is_empty() || items.len() > 10_000 {
        return refused("loads_newton requires 1 to 10000 entries");
    }
    let Some(loads) = items.iter().map(Value::as_f64).collect::<Option<Vec<_>>>() else {
        return refused("every load must be a finite JSON number");
    };
    if loads.iter().any(|v| !v.is_finite()) {
        return refused("every load must be finite");
    }
    let baseline = revalidate_saved_shaft(session, document, revision);
    if baseline["status"] != "pass" {
        return json!({"status":"refused","document":document,"revision":revision,"reason":"saved model did not revalidate","baseline":baseline});
    }
    let Some(record) = session.doc.metadata.0.get(GRAPH_METADATA_KEY) else {
        return refused("no saved graph");
    };
    let (candidate, binding) = match decode_saved_shaft(record) {
        Ok(value) => value,
        Err(error) => return refused(&error),
    };
    let screened = match candidate.graph().screen_supported_loads(candidate.graph().revision(), &binding.diameter_node, load_node, &loads) {
        Ok(value) => value,
        Err(error) => return refused(&error),
    };
    if session.design_revision() != revision || cancelled(session) {
        return refused("document changed or screening cancelled");
    }
    let accepted = screened.iter().filter(|x| x.is_some()).count();
    json!({"status":"screened","document":document,"revision":revision,"graph_revision":candidate.graph().revision(),"load_node":load_node,
        "count":loads.len(),"accepted":accepted,"diameters_m":screened,"scope":"numerical beam screen only; null means out of numeric or check domain; no candidate, CAD change, gear/fit analysis or physical approval"})
}

/// Generate and screen a bounded load range server-side; return extrema, not all values.
pub fn screen_saved_shaft_range(session: &mut Session, document: &str, revision: u64, load_node: &str, range: &Value) -> Value {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Range {
        start_newton: f64,
        step_newton: f64,
        count: usize,
    }
    let refused = |reason: &str| json!({"status":"refused","document":document,"revision":revision,"reason":reason});
    let Ok(r) = serde_json::from_value::<Range>(range.clone()) else {
        return refused("invalid range");
    };
    if !r.start_newton.is_finite() || !r.step_newton.is_finite() || !(1..=10_000).contains(&r.count) {
        return refused("invalid range");
    }
    let loads: Vec<f64> = (0..r.count).map(|i| r.start_newton + (i as f64) * r.step_newton).collect();
    if loads.iter().any(|v| !v.is_finite()) {
        return refused("range arithmetic overflow");
    }
    let mut receipt = screen_saved_shaft_loads(session, document, revision, load_node, &json!(&loads));
    if receipt["status"] != "screened" {
        return receipt;
    }
    let Some(values) = receipt.get("diameters_m").and_then(Value::as_array) else {
        return refused("screening result missing values");
    };
    if values.len() != r.count {
        return refused("screening result length mismatch");
    }
    let mut min: Option<(f64, usize)> = None;
    let mut max: Option<(f64, usize)> = None;
    let mut accepted = 0usize;
    for (i, item) in values.iter().enumerate() {
        if item.is_null() {
            continue;
        }
        let Some(value) = item.as_f64().filter(|v| v.is_finite() && *v > 0.0) else {
            return refused("invalid screening result");
        };
        accepted += 1;
        if min.is_none_or(|(v, _)| value < v) {
            min = Some((value, i));
        }
        if max.is_none_or(|(v, _)| value > v) {
            max = Some((value, i));
        }
    }
    if receipt["accepted"].as_u64() != Some(accepted as u64) {
        return refused("screening count mismatch");
    }
    let endpoint =
        |value: Option<(f64, usize)>| value.map(|(diameter, index)| json!({"index":index,"load_newton":loads[index],"diameter_m":diameter}));
    if let Some(object) = receipt.as_object_mut() {
        object.remove("diameters_m");
        object.insert("minimum".into(), json!(endpoint(min)));
        object.insert("maximum".into(), json!(endpoint(max)));
        object.insert("rejected".into(), json!(r.count - accepted));
    }
    receipt
}

/// Change a saved shaft load and regenerate a diameter parameter within the native CAD transaction.
/// The parameter must drive the bound body's outer diameter in mm; an optional second parameter
/// drives its bore diameter. Other engineering and manufacturing consequences are not implemented.
pub fn change_saved_shaft_load(
    session: &mut Session,
    document: &str,
    revision: u64,
    load_node: &str,
    load_newton: f64,
    diameter_parameter: &str,
    bore_parameter: Option<&str>,
) -> Value {
    use crate::engineering_graph::{Operation, Quantity, Unit};
    let refuse = |reason: &str| json!({"status":"refused","document":document,"base_revision":revision,"reason":reason});
    if !load_newton.is_finite()
        || diameter_parameter.trim().is_empty()
        || diameter_parameter.len() > 128
        || bore_parameter.is_some_and(|name| name.trim().is_empty() || name.len() > 128 || name == diameter_parameter)
    {
        return refuse("invalid load or parameter identity");
    }
    let baseline = revalidate_saved_shaft(session, document, revision);
    if baseline["status"] != "pass" {
        return json!({"status":"refused","document":document,"base_revision":revision,"reason":"saved graph and native model did not revalidate","baseline":baseline});
    }
    let Some(record) = session.doc.metadata.0.get(GRAPH_METADATA_KEY) else {
        return refuse("no saved graph");
    };
    let (old, binding) = match decode_saved_shaft(record) {
        Ok(v) => v,
        Err(e) => return refuse(&e),
    };
    let is_load = old.graph().definition().into_iter().any(|(id, op)| {
        id == binding.diameter_node
            && matches!(op, Operation::ShaftDiameter { load, .. } | Operation::SupportedShaftDiameter { load, .. } if load == load_node)
    });
    if !is_load {
        return refuse("input is not the bound shaft load");
    }
    let next = match old.graph().prepare(old.graph().revision(), load_node, Quantity::new(load_newton, Unit::Newton)) {
        Ok(v) => v,
        Err(e) => return refuse(&e),
    };
    let prepared = match crate::engineering_graph_binding::prepare_shaft_checks(&next, &binding) {
        Ok(v) => v,
        Err(e) => return refuse(&e),
    };
    let mut steps = vec![
        json!({"command":"parameters.change","params":{"name":diameter_parameter,"expression":format!("{:.15} mm",prepared.outer_diameter_mm())}}),
    ];
    if let Some(name) = bore_parameter {
        steps.push(json!({"command":"parameters.change","params":{"name":name,"expression":format!("{:.15} mm",prepared.bore_diameter_mm())}}));
    }
    if let Some(gear) = &binding.gear {
        steps.push(json!({"command":"gear.edit","params":{"component":gear.component_id,"bore_diameter":prepared.outer_diameter_mm() + 2.0 * gear.radial_clearance_mm}}));
    }
    let mut receipt = execute_shaft_candidate(session, document, revision, &steps, &next, &binding);
    if let Some(object) = receipt.as_object_mut() {
        object.insert("recomputed_nodes".into(), json!(next.receipt().recomputed));
        object.insert(
            "unsupported_consequences".into(),
            json!(["bearing selection and life", "gear tooth design", "housing strength", "manufacturing and inspection", "physical validation"]),
        );
    }
    receipt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shaft_load_change_resizes_gear_bore_atomically() {
        use crate::engineering_graph::{Graph, Operation, Quantity, Unit};
        use crate::engineering_graph_binding::{GearBinding, GearFitBinding, ShaftBinding};
        let input = |value, unit| Operation::Input(Quantity::new(value, unit));
        let graph = Graph::new(
            vec![
                ("load".into(), input(2000.0, Unit::Newton)),
                ("length".into(), input(0.15, Unit::Metre)),
                ("span".into(), input(0.07, Unit::Metre)),
                ("modulus".into(), input(210e9, Unit::Pascal)),
                ("limit".into(), input(0.000005, Unit::Metre)),
                ("ratio".into(), input(0.0, Unit::Ratio)),
                (
                    "diameter".into(),
                    Operation::SupportedShaftDiameter {
                        load: "load".into(),
                        length: "span".into(),
                        modulus: "modulus".into(),
                        deflection: "limit".into(),
                        bore_ratio: "ratio".into(),
                    },
                ),
                ("bore".into(), Operation::MultiplyRatio { source: "diameter".into(), ratio: "ratio".into() }),
            ],
            vec!["diameter".into()],
        )
        .unwrap();
        let candidate = graph.prepare(0, "load", Quantity::new(2000.0, Unit::Newton)).unwrap();
        let diameter = candidate.graph().get("diameter").unwrap().value * 1000.0;
        let mut s = Session::default();
        s.execute("parameters.add", &json!({"name":"shaft_od","expression":format!("{diameter:.15} mm")})).unwrap();
        s.execute("solid.cylinder", &json!({"radius":"shaft_od / 2","height":150,"body_name":"Shaft"})).unwrap();
        let feature = s.doc.features.last().unwrap().id;
        let gear = s
            .execute("gear.insert", &json!({"name":"DriveGear","module":2,"teeth":30,"face_width":10,"bore_diameter":diameter+0.2,"flank_points":3}))
            .unwrap();
        let component = gear["component"].as_u64().unwrap();
        let binding = ShaftBinding {
            diameter_node: "diameter".into(),
            bore_node: "bore".into(),
            bore_ratio_node: "ratio".into(),
            length_node: "length".into(),
            analysis_span_node: Some("span".into()),
            feature_id: feature,
            body_name: "Shaft".into(),
            origin_mm: [0.0; 3],
            bounds_tolerance_mm: 0.0001,
            volume_tolerance_mm3: 0.0001,
            envelopes: vec![],
            torsion: None,
            supports: None,
            bearing_life: None,
            mounting: None,
            strength: None,
            gear: Some(GearBinding {
                component_id: component,
                radial_clearance_mm: 0.1,
                face_width_mm: 10.0,
                tolerance_mm: 0.0001,
                fit: Some(GearFitBinding {
                    shaft_lower_deviation_mm: -0.01,
                    shaft_upper_deviation_mm: 0.0,
                    bore_lower_deviation_mm: 0.0,
                    bore_upper_deviation_mm: 0.01,
                    min_diametral_clearance_mm: 0.19,
                    max_diametral_clearance_mm: 0.23,
                }),
            }),
        };
        let id = s.document_id.clone();
        let rev = s.design_revision();
        let init = execute_shaft_candidate(
            &mut s,
            &id,
            rev,
            &[json!({"command":"solid.box","params":{"length":1,"width":1,"height":1,"corner":[200,0,0]}})],
            &candidate,
            &binding,
        );
        assert_eq!(init["status"], "committed", "{init}");
        let rev = s.design_revision();
        let changed = change_saved_shaft_load(&mut s, &id, rev, "load", 4000.0, "shaft_od", None);
        assert_eq!(changed["status"], "committed", "{changed}");
        assert_eq!(changed["gear_fit_screen"]["status"], "conditional_pass");
        assert!(changed["checks"].as_array().unwrap().iter().any(|c| c["kind"] == "component_cylinder_axis" && c["passed"] == true));
        let rev = s.design_revision();
        assert_eq!(revalidate_saved_shaft(&mut s, &id, rev)["status"], "pass");
        let prior = serde_json::to_value(&*s.doc).unwrap();
        let rev = s.design_revision();
        let too_large = change_saved_shaft_load(&mut s, &id, rev, "load", 100000.0, "shaft_od", None);
        assert_eq!(too_large["status"], "rolled_back", "{too_large}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), prior);
        let rev = s.design_revision();
        assert_eq!(revalidate_saved_shaft(&mut s, &id, rev)["status"], "pass");
    }

    #[test]
    fn shaft_candidate_checks_measured_geometry_before_commit_and_rolls_back_mismatch() {
        use crate::engineering_graph::{Graph, Operation, Quantity, Unit};
        use crate::engineering_graph_binding::ShaftBinding;
        let input = |v, u| Operation::Input(Quantity::new(v, u));
        let graph = Graph::new(
            vec![
                ("load".into(), input(1000.0, Unit::Newton)),
                ("length".into(), input(0.15, Unit::Metre)),
                ("modulus".into(), input(210e9, Unit::Pascal)),
                ("limit".into(), input(0.000005, Unit::Metre)),
                ("ratio".into(), input(0.0, Unit::Ratio)),
                (
                    "diameter".into(),
                    Operation::ShaftDiameter {
                        load: "load".into(),
                        length: "length".into(),
                        modulus: "modulus".into(),
                        deflection: "limit".into(),
                        bore_ratio: "ratio".into(),
                    },
                ),
                ("bore".into(), Operation::MultiplyRatio { source: "diameter".into(), ratio: "ratio".into() }),
            ],
            vec!["diameter".into()],
        )
        .unwrap();
        let candidate = graph.prepare(0, "load", Quantity::new(2000.0, Unit::Newton)).unwrap();
        let radius = candidate.graph().get("diameter").unwrap().value * 500.0;
        let mut s = Session::default();
        s.execute("parameters.add", &json!({"name":"shaft_od","expression":format!("{:.15} mm",radius * 2.0)})).unwrap();
        s.execute("solid.cylinder", &json!({"radius":"shaft_od / 2","height":150.0,"body_name":"Shaft"})).unwrap();
        let feature = s.doc.features.last().unwrap().id;
        let name = s.model.state().bodies.iter().find(|b| b.feature == feature).unwrap().name.clone();
        let mut binding = ShaftBinding {
            diameter_node: "diameter".into(),
            bore_node: "bore".into(),
            bore_ratio_node: "ratio".into(),
            length_node: "length".into(),
            analysis_span_node: None,
            feature_id: feature,
            body_name: name,
            origin_mm: [0.0; 3],
            bounds_tolerance_mm: 0.0001,
            volume_tolerance_mm3: 0.0001,
            envelopes: vec![],
            torsion: None,
            supports: None,
            bearing_life: None,
            mounting: None,
            strength: None,
            gear: None,
        };
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let steps = [json!({"command":"solid.box","params":{"length":1,"width":1,"height":1,"corner":[200,0,0]}})];
        let receipt = execute_shaft_candidate(&mut s, &id, revision, &steps, &candidate, &binding);
        assert_eq!(receipt["status"], "committed", "{receipt}");
        assert_eq!(receipt["checks"].as_array().unwrap().len(), 2);
        assert_eq!(receipt["engineering_graph_persisted"], true);
        assert_eq!(receipt["manufacturing_requirements"]["status"], "unknown");
        assert_eq!(receipt["manufacturing_requirements"]["document_revision"], receipt["result_revision"]);
        assert_eq!(receipt["manufacturing_requirements"]["inspection"]["status"], "not_run");
        let saved = s.doc.metadata.0.get(GRAPH_METADATA_KEY).unwrap();
        assert_eq!(saved["verification_status"], "not_run");
        assert!(decode_saved_shaft(saved).is_ok());
        let mut forged = saved.clone();
        forged["verification_status"] = json!("pass");
        assert!(decode_saved_shaft(&forged).is_err());
        let mut invalid = saved.clone();
        invalid["nodes"][0]["operation"]["kind"] = json!("unrecognized");
        assert!(decode_saved_shaft(&invalid).is_err());
        let bytes = solidcraft_io::write_design_container(&s.doc).unwrap();
        let reopened = solidcraft_io::read_design(&bytes).unwrap();
        assert_eq!(reopened.metadata.0.get(GRAPH_METADATA_KEY), Some(saved));
        let before = serde_json::to_value(&*s.doc).unwrap();
        let revision = s.design_revision();
        binding.origin_mm[0] = 10.0;
        let failure = execute_shaft_candidate(&mut s, &id, revision, &steps, &candidate, &binding);
        assert_eq!(failure["status"], "rolled_back", "{failure}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
        let rev = s.design_revision();
        let checked = revalidate_saved_shaft(&mut s, &id, rev);
        assert_eq!(checked["status"], "pass", "{checked}");
        assert_eq!(checked["manufacturing_requirements"]["document_revision"], rev);
        assert_eq!(checked["manufacturing_requirements"]["status"], "unknown");
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc.metadata.0.get(GRAPH_METADATA_KEY).is_none());
        let undo_rev = s.design_revision();
        let after_undo = revalidate_saved_shaft(&mut s, &id, undo_rev);
        assert_eq!(after_undo["status"], "unknown", "{after_undo}");
        s.execute("edit.redo", &json!({})).unwrap();
        let redo_rev = s.design_revision();
        let after_redo = revalidate_saved_shaft(&mut s, &id, redo_rev);
        assert_eq!(after_redo["status"], "pass", "{after_redo}");
        let change_rev = s.design_revision();
        let changed = change_saved_shaft_load(&mut s, &id, change_rev, "load", 4000.0, "shaft_od", None);
        assert_eq!(changed["status"], "committed", "{changed}");
        assert!(changed["recomputed_nodes"].as_array().unwrap().iter().any(|n| n == "diameter"));
        let final_rev = s.design_revision();
        let final_check = revalidate_saved_shaft(&mut s, &id, final_rev);
        assert_eq!(final_check["status"], "pass", "{final_check}");
        s.execute("solid.cylinder", &json!({"radius":radius / 4.0,"height":152.0,"base":[0,0,-1],"operation":"cut","targets":["Shaft"]})).unwrap();
        let changed = s.design_revision();
        let checked = revalidate_saved_shaft(&mut s, &id, changed);
        assert_ne!(checked["status"], "pass", "{checked}");
        assert!(checked.get("manufacturing_requirements").is_none());
    }

    #[test]
    fn initialization_refuses_untrusted_graph_before_mutation() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let before = serde_json::to_value(&*s.doc).unwrap();
        let steps = [json!({"command":"solid.box","params":{"length":1,"width":1,"height":1}})];
        let response = initialize_shaft_record(&mut s, &id, revision, &json!({"verification_status":"pass"}), &steps);
        assert_eq!(response["status"], "refused", "{response}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
    }

    #[test]
    fn gear_component_axis_refuses_missing_and_ambiguous_bodies() {
        let mut s = Session::default();
        let component = s.execute("component.create", &json!({"name":"Ambiguous","activate":true})).unwrap()["component"].as_u64().unwrap();
        let requirement = Requirement::ComponentCylinderAxis {
            component_id: component,
            center_xy_mm: [0.0, 0.0],
            radius_mm: 5.0,
            z_mm: [0.0, 10.0],
            tolerance_mm: 0.001,
        };
        let missing = check_measured(&s, 0, &requirement);
        assert_eq!(missing["passed"], false);
        assert_eq!(missing["error"], "component has no evaluated body");
        s.execute("solid.cylinder", &json!({"radius":5,"height":10,"operation":"new"})).unwrap();
        s.execute("solid.cylinder", &json!({"radius":5,"height":10,"base":[20,0,0],"operation":"new"})).unwrap();
        let ambiguous = check_measured(&s, 0, &requirement);
        assert_eq!(ambiguous["passed"], false);
        assert_eq!(ambiguous["error"], "component has multiple evaluated bodies");
    }

    #[test]
    fn gear_component_axis_survives_rebuild_and_failure_rolls_back() {
        let mut s = Session::default();
        let gear =
            s.execute("gear.insert", &json!({"name":"DriveGear","module":2,"teeth":30,"face_width":10,"bore_diameter":25,"flank_points":3})).unwrap();
        let component = gear["component"].as_u64().unwrap();
        let initial = s.model.state().bodies.iter().find(|b| b.component == component).unwrap().feature;
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let requirement = |radius| Requirement::ComponentCylinderAxis {
            component_id: component,
            center_xy_mm: [0.0, 0.0],
            radius_mm: radius,
            z_mm: [0.0, 10.0],
            tolerance_mm: 0.001,
        };
        let steps = [json!({"command":"gear.edit","params":{"component":component,"bore_diameter":26}})];
        let committed = execute(&mut s, &id, revision, &steps, &[requirement(13.0)]);
        assert_eq!(committed["status"], "committed", "{committed}");
        assert_ne!(s.model.state().bodies.iter().find(|b| b.component == component).unwrap().feature, initial);
        let before = serde_json::to_value(&*s.doc).unwrap();
        let rev = s.design_revision();
        let failed =
            execute(&mut s, &id, rev, &[json!({"command":"gear.edit","params":{"component":component,"bore_diameter":27}})], &[requirement(13.0)]);
        assert_eq!(failed["status"], "rolled_back", "{failed}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
        assert_eq!(check_measured(&s, 0, &requirement(13.0))["passed"], true);
    }

    #[test]
    fn cylinder_axis_rejects_offset_bore_and_rolls_back() {
        let mut s = Session::default();
        s.execute("solid.cylinder", &json!({"radius":10,"height":10,"body_name":"Ring"})).unwrap();
        let feature = s.doc.features.last().unwrap().id;
        s.execute("solid.cylinder", &json!({"radius":5,"height":12,"base":[1,0,-1],"operation":"cut","targets":["Ring"]})).unwrap();
        let req = [Requirement::CylinderAxis {
            feature_id: feature,
            body_name: "Ring".into(),
            center_xy_mm: [0.0, 0.0],
            radius_mm: 5.0,
            z_mm: [0.0, 10.0],
            tolerance_mm: 0.001,
        }];
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let before = serde_json::to_value(&*s.doc).unwrap();
        let r = execute(&mut s, &id, revision, &[json!({"command":"solid.box","params":{"length":1,"width":1,"height":1,"corner":[20,0,0]}})], &req);
        assert_eq!(r["status"], "rolled_back", "{r}");
        assert_eq!(r["checks"][0]["kind"], "cylinder_axis");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
        assert_eq!(
            check_measured(
                &s,
                0,
                &Requirement::CylinderAxis {
                    feature_id: feature,
                    body_name: "Ring".into(),
                    center_xy_mm: [1.0, 0.0],
                    radius_mm: 5.0,
                    z_mm: [0.0, 10.0],
                    tolerance_mm: 0.001
                }
            )["passed"],
            true
        );
    }

    #[test]
    fn measured_requirements_validate_and_check_native_body_measurements() {
        assert!(
            parse_requirements(
                &json!([{"kind":"body_bounds","feature_id":1,"body_name":"Box","min_mm":[1,0,0],"max_mm":[0,8,4],"tolerance_mm":0.1}])
            )
            .is_err()
        );
        assert!(
            validate_requirements(&[Requirement::BodyVolume { feature_id: 1, body_name: "Box".into(), equals_mm3: f64::NAN, tolerance_mm3: 0.0 }])
                .is_err()
        );
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length":10,"width":8,"height":4,"corner":[0,0,0]})).unwrap();
        let feature = s.doc.features.last().unwrap().id;
        let body = s.model.state().bodies.iter().find(|b| b.feature == feature).unwrap().clone();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let req = [
            Requirement::BodyVolume { feature_id: feature, body_name: body.name.clone(), equals_mm3: 320.0, tolerance_mm3: 1e-6 },
            Requirement::BodyBounds {
                feature_id: feature,
                body_name: body.name.clone(),
                min_mm: [0.0; 3],
                max_mm: [10.0, 8.0, 4.0],
                tolerance_mm: 1e-6,
            },
        ];
        let receipt =
            execute(&mut s, &id, revision, &[json!({"command":"solid.box","params":{"length":1,"width":1,"height":1,"corner":[20,0,0]}})], &req);
        assert_eq!(receipt["status"], "committed", "{receipt}");
        assert_eq!(receipt["checks"][0]["actual_mm3"], 320.0);
        assert!(receipt["checks"][0]["measured_by"].is_string());
        assert!(body.has_cached_measure());
    }

    #[test]
    fn missing_measured_target_error_is_reported_and_rolled_back() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length":10,"width":8,"height":4,"corner":[0,0,0]})).unwrap();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let before = serde_json::to_value(&*s.doc).unwrap();
        let req = [Requirement::BodyVolume { feature_id: u64::MAX, body_name: "Missing".into(), equals_mm3: 10.0, tolerance_mm3: 0.1 }];
        let receipt =
            execute(&mut s, &id, revision, &[json!({"command":"solid.box","params":{"length":1,"width":1,"height":1,"corner":[20,0,0]}})], &req);
        assert_eq!(receipt["status"], "rolled_back", "{receipt}");
        assert_eq!(receipt["checks"][0]["error"], "unknown feature id 18446744073709551615");
        assert!(receipt["reason"].as_str().unwrap().contains("unknown feature id"), "{receipt}");
        assert!(!receipt["reason"].to_string().contains("null"), "{receipt}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
    }

    #[test]
    fn finite_requirement_delta_overflow_is_detected() {
        assert_eq!(absolute_error(f64::MAX, -f64::MAX), None);
    }

    #[test]
    fn parameter_requirement_commits_and_rolls_back_mismatch() {
        let mut s = Session::default();
        s.execute("parameters.add", &json!({"name":"width", "expression":"10 mm"})).unwrap();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let change = [json!({"command":"parameters.change", "params":{"name":"width","expression":"20 mm"}})];
        let expected = [Requirement::ParameterLength { name:"width".into(), equals_mm:20.0, tolerance_mm:1e-6 }];
        let result = execute(&mut s, &id, revision, &change, &expected);
        assert_eq!(result["status"], "committed", "{result}");
        assert_eq!(result["checks"][0]["passed"], true);
        let before = serde_json::to_value(&*s.doc).unwrap();
        let revision = s.design_revision();
        let mismatch = [Requirement::ParameterLength { name:"width".into(), equals_mm:40.0, tolerance_mm:1e-6 }];
        let result = execute(&mut s, &id, revision, &change, &mismatch);
        assert_eq!(result["status"], "rolled_back", "{result}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
    }

    #[test]
    fn cylinder_cut_is_atomic_and_undoable() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let steps = [
            json!({"command":"solid.box","params":{"length":60,"width":40,"height":12,"body_name":"Plate"}}),
            json!({"command":"solid.cylinder","params":{"base":[10,20,-1],"radius":3,"height":14,"operation":"cut","targets":["Plate"]}}),
        ];
        let receipt = execute(&mut s, &id, revision, &steps, &[Requirement::BodyCount { equals: 1 }, Requirement::FeatureCount { equals: 2 }]);
        assert_eq!(receipt["status"], "committed", "{receipt}");
        let body = &s.model.state().bodies[0];
        let volume = body.measure().unwrap().volume;
        let expected = 60.0 * 40.0 * 12.0 - std::f64::consts::PI * 9.0 * 12.0;
        assert!((volume - expected).abs() < 1e-4, "{volume} != {expected}");
        assert_eq!(s.undo.len(), 1);
        s.execute("edit.undo", &json!({})).unwrap();
        assert!(s.doc.features.is_empty());
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(s.doc.features.len(), 2);
    }

    #[test]
    fn cylindrical_clearance_rejects_blind_hole_even_with_compensating_cut() {
        let mut s=Session::default();
        s.execute("solid.box",&json!({"length":100,"width":60,"height":6,"corner":[-50,-30,0],"body_name":"Mount"})).unwrap();
        s.execute("solid.cylinder",&json!({"base":[40,0,-1],"radius":3,"height":8,"operation":"cut","targets":["Mount"]})).unwrap();
        let req=Requirement::CylinderClear {feature_id:1,body_name:"Mount".into(),center_xy_mm:[40.,0.],radius_mm:3.,z_mm:[0.,6.]};
        assert_eq!(check_measured(&s,0,&req)["passed"],true);
        s.execute("edit.undo",&json!({})).unwrap();
        s.execute("solid.cylinder",&json!({"base":[40,0,3],"radius":3,"height":4,"operation":"cut","targets":["Mount"]})).unwrap();
        s.execute("solid.cylinder",&json!({"base":[20,20,3],"radius":3,"height":4,"operation":"cut","targets":["Mount"]})).unwrap();
        assert_eq!(check_measured(&s,0,&req)["passed"],false);
    }

    #[test]
    fn cylinder_component_creation_is_refused_before_edits() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let receipt = execute(
            &mut s,
            &id,
            revision,
            &[json!({"command":"solid.cylinder","params":{"radius":5,"height":10,"operation":"new_component"}})],
            &[Requirement::BodyCount { equals: 1 }],
        );
        assert_eq!(receipt["status"], "refused", "{receipt}");
        assert!(s.doc.features.is_empty());
    }

    #[test]
    fn measured_mismatch_receipt_rolls_back() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length":10,"width":8,"height":4,"corner":[0,0,0]})).unwrap();
        let feature = s.doc.features.last().unwrap().id;
        let body = s.model.state().bodies.iter().find(|b| b.feature == feature).unwrap().clone();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let before = serde_json::to_value(&*s.doc).unwrap();
        let req = [Requirement::BodyVolume { feature_id: feature, body_name: body.name.clone(), equals_mm3: 321.0, tolerance_mm3: 0.1 }];
        let receipt =
            execute(&mut s, &id, revision, &[json!({"command":"solid.box","params":{"length":1,"width":1,"height":1,"corner":[20,0,0]}})], &req);
        assert_eq!(receipt["status"], "rolled_back", "{receipt}");
        assert_eq!(receipt["checks"][0]["passed"], false);
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
    }

    #[test]
    fn episode_rejects_failing_features_and_restores_history() {
        let mut s = Session::default();
        s.execute("parameters.add", &json!({"name":"wall", "expression":"1 mm"})).unwrap();
        s.execute("solid.box", &json!({"length":20,"width":10,"height":6,"corner":[0,0,0]})).unwrap();
        s.execute("solid.shell", &json!({"faces":[[10,5,6]],"thickness":"wall","name":"Hollow"})).unwrap();
        let before = serde_json::to_value(&*s.doc).unwrap();
        let undo = s.undo.len();
        let id = s.document_id.clone();
        let rev = s.design_revision();
        let one_body = [Requirement::BodyCount { equals: 1 }];
        let receipt = execute(&mut s, &id, rev, &[json!({"command":"parameters.change", "params":{"name":"wall","expression":"30 mm"}})], &one_body);
        assert_eq!(receipt["status"], "rolled_back", "{receipt}");
        assert_eq!(receipt["failing"][0]["name"], "Hollow", "{receipt}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
        assert_eq!(s.undo.len(), undo);
        let stale = execute(
            &mut s,
            &id,
            rev.wrapping_add(1),
            &[json!({"command":"parameters.change", "params":{"name":"wall","expression":"1.2 mm"}})],
            &one_body,
        );
        assert_eq!(stale["status"], "refused", "{stale}");
        let current = s.design_revision();
        let accepted =
            execute(&mut s, &id, current, &[json!({"command":"parameters.change", "params":{"name":"wall","expression":"1.2 mm"}})], &one_body);
        assert_eq!(accepted["status"], "committed", "{accepted}");
    }

    #[test]
    fn episode_rejects_unadmitted_commands_and_failed_requirements() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let rev = s.design_revision();
        let zero_bodies = [Requirement::BodyCount { equals: 0 }];
        let refused = execute(&mut s, &id, rev, &[json!({"command":"file.save", "params":{"path":"x.sc"}})], &zero_bodies);
        assert_eq!(refused["status"], "refused");
        assert_eq!(s.design_revision(), rev);
        let wrong_count = [Requirement::BodyCount { equals: 2 }];
        let rejected = execute(&mut s, &id, rev, &[json!({"command":"solid.box", "params":{"length":10,"width":10,"height":10}})], &wrong_count);
        assert_eq!(rejected["status"], "rolled_back", "{rejected}");
        assert!(rejected["reason"].as_str().unwrap().contains("expected 2, got 1"));
        assert_eq!(rejected["checks"][0]["actual"], 1);
        assert!(s.doc.features.is_empty());
    }

    #[test]
    fn episode_refuses_unverified_or_provisional_baselines() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        s.set_validation(solidcraft_kernel::Validation::Off);
        let requirements = [Requirement::BodyCount { equals: 1 }];
        let receipt = execute(&mut s, &id, revision, &[json!({"command":"solid.box", "params":{"length":10,"width":10,"height":10}})], &requirements);
        assert_eq!(receipt["status"], "refused", "{receipt}");
        assert!(receipt["reason"].as_str().unwrap().contains("validation"));

        s.set_validation(solidcraft_kernel::Validation::EachFeature);
        s.provisional = true;
        let receipt = execute(&mut s, &id, revision, &[json!({"command":"solid.box", "params":{"length":10,"width":10,"height":10}})], &requirements);
        assert_eq!(receipt["status"], "refused", "{receipt}");
        assert!(receipt["reason"].as_str().unwrap().contains("provisional"));
        assert!(s.doc.features.is_empty());
    }

    #[test]
    fn baseline_rechecks_existing_features_after_validation_mode_changes() {
        let mut s = Session::default();
        s.execute("parameters.add", &json!({"name":"wall", "expression":"1 mm"})).unwrap();
        s.execute("solid.box", &json!({"length":20,"width":10,"height":6,"corner":[0,0,0]})).unwrap();
        s.execute("solid.shell", &json!({"faces":[[10,5,6]],"thickness":"wall","name":"Hollow"})).unwrap();
        s.set_validation(solidcraft_kernel::Validation::Off);
        s.execute("parameters.change", &json!({"name":"wall", "expression":"30 mm"})).unwrap();
        s.set_validation(solidcraft_kernel::Validation::EachFeature);

        let before = serde_json::to_value(&*s.doc).unwrap();
        let document = s.document_id.clone();
        let revision = s.design_revision();
        let receipt = execute(
            &mut s,
            &document,
            revision,
            &[json!({"command":"parameters.add", "params":{"name":"unrelated","expression":"2 mm"}})],
            &[Requirement::BodyCount { equals: 1 }, Requirement::FeatureCount { equals: 2 }],
        );
        assert_eq!(receipt["status"], "refused", "{receipt}");
        assert!(receipt["reason"].as_str().unwrap().contains("baseline contains failing"), "{receipt}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before, "candidate commands did not run");
    }

    #[test]
    fn episode_refuses_an_active_model_sketch_editor() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        s.active_sketch = Some(17);
        let verification = revalidate_saved_shaft(&mut s, &id, revision);
        assert_eq!(verification["status"], "unknown", "{verification}");
        assert!(verification["reason"].as_str().unwrap().contains("edits"));
        let receipt = execute(
            &mut s,
            &id,
            revision,
            &[json!({"command":"solid.box", "params":{"length":10,"width":10,"height":10}})],
            &[Requirement::BodyCount { equals: 1 }],
        );
        assert_eq!(receipt["status"], "refused", "{receipt}");
        assert!(receipt["reason"].as_str().unwrap().contains("editors"));
        assert!(s.doc.features.is_empty());
    }

    #[test]
    fn requirement_parser_refuses_empty_unknown_and_extra_fields() {
        assert!(parse_requirements(&json!([])).is_err());
        assert!(parse_requirements(&json!([{"kind":"volume","equals":10}])).is_err());
        assert!(parse_requirements(&json!([{"kind":"body_count","equals":1,"within":0.01}])).is_err());
        assert!(parse_requirements(&json!([{"kind":"body_count","equals":1}])).is_ok());
    }

    #[test]
    fn episode_reports_measured_body_and_feature_counts() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let requirements = [Requirement::BodyCount { equals: 1 }, Requirement::FeatureCount { equals: 1 }];
        let receipt = execute(&mut s, &id, revision, &[json!({"command":"solid.box", "params":{"length":10,"width":10,"height":10}})], &requirements);
        assert_eq!(receipt["status"], "committed", "{receipt}");
        assert_eq!(receipt["checks"][0]["actual"], 1);
        assert_eq!(receipt["checks"][1]["actual"], 1);
        assert_eq!(receipt["requirements_checked"], true);
    }

    #[test]
    fn a_multi_command_episode_is_one_undo_and_redo_step() {
        let mut s = Session::default();
        s.execute("solid.box", &json!({"length":8,"width":8,"height":8,"name":"Existing"})).unwrap();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let requirements = [Requirement::BodyCount { equals: 3 }, Requirement::FeatureCount { equals: 3 }];
        let receipt = execute(
            &mut s,
            &id,
            revision,
            &[
                json!({"command":"solid.box", "params":{"length":10,"width":10,"height":10,"corner":[40,0,0],"name":"A"}}),
                json!({"command":"solid.box", "params":{"length":5,"width":5,"height":5,"corner":[60,0,0],"name":"B"}}),
            ],
            &requirements,
        );
        assert_eq!(receipt["status"], "committed", "{receipt}");
        assert_eq!(s.undo.len(), 2);
        assert_eq!(s.undo[0].label, "Box");
        assert_eq!(s.undo[1].label, "Engineering episode");
        assert_eq!(s.undo[1].steps, 2);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(s.doc.features.len(), 1);
        assert_eq!(s.model.state().bodies.len(), 1);
        s.execute("edit.redo", &json!({})).unwrap();
        assert_eq!(s.doc.features.len(), 3);
        assert_eq!(s.model.state().bodies.len(), 3);
    }
    #[test]
    fn a_late_command_failure_reverts_earlier_edits() {
        let mut s = Session::default();
        let id = s.document_id.clone();
        let revision = s.design_revision();
        let before = serde_json::to_value(&*s.doc).unwrap();
        let receipt = execute(
            &mut s,
            &id,
            revision,
            &[
                json!({"command":"parameters.add", "params":{"name":"width","expression":"10 mm"}}),
                json!({"command":"parameters.add", "params":{"name":"width","expression":"20 mm"}}),
            ],
            &[Requirement::FeatureCount { equals: 1 }],
        );
        assert_eq!(receipt["status"], "rolled_back", "{receipt}");
        assert_eq!(receipt["steps"].as_array().unwrap().len(), 2);
        assert!(receipt["steps"][1]["error"].is_string(), "{receipt}");
        assert_eq!(serde_json::to_value(&*s.doc).unwrap(), before);
    }
}
