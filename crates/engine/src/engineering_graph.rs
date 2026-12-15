//! Isolated prototype: SI quantities, dependency graph, and cantilever shaft sizing.
//! No CAD changes or physical certification are performed by this module.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Newton,
    Metre,
    Pascal,
    Ratio,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantity {
    pub value: f64,
    pub unit: Unit,
}
impl Quantity {
    pub fn new(value: f64, unit: Unit) -> Self {
        Self { value, unit }
    }
}
#[derive(Clone, Debug)]
pub enum Operation {
    Input(Quantity),
    /// Circular hollow constant-section Euler-Bernoulli cantilever, end point load.
    ShaftDiameter {
        load: String,
        length: String,
        modulus: String,
        deflection: String,
        bore_ratio: String,
    },
    /// Simply supported, constant hollow section with a centered point load.
    SupportedShaftDiameter {
        load: String,
        length: String,
        modulus: String,
        deflection: String,
        bore_ratio: String,
    },
    Scale {
        source: String,
        factor: f64,
    },
    MultiplyRatio {
        source: String,
        ratio: String,
    },
}
impl Operation {
    fn dependencies(&self) -> Vec<&str> {
        match self {
            Self::Input(_) => vec![],
            Self::ShaftDiameter { load, length, modulus, deflection, bore_ratio }
            | Self::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio } => vec![load, length, modulus, deflection, bore_ratio],
            Self::Scale { source, .. } => vec![source],
            Self::MultiplyRatio { source, ratio } => vec![source, ratio],
        }
    }
    fn unit(&self) -> Unit {
        match self {
            Self::Input(q) => q.unit,
            Self::ShaftDiameter { .. } | Self::SupportedShaftDiameter { .. } => Unit::Metre,
            Self::Scale { .. } | Self::MultiplyRatio { .. } => Unit::Metre,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Graph {
    nodes: BTreeMap<String, Operation>,
    order: Vec<String>,
    values: BTreeMap<String, Quantity>,
    revision: u64,
    required_checks: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Candidate {
    graph: Graph,
    receipt: Receipt,
}
impl Candidate {
    pub fn graph(&self) -> &Graph {
        &self.graph
    }
    pub fn receipt(&self) -> &Receipt {
        &self.receipt
    }
}
#[derive(Clone, Debug)]
pub struct Receipt {
    pub revision: u64,
    pub recomputed: Vec<String>,
    pub shaft_deflection_check: Check,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Pass,
    Fail,
    Unknown,
    NotRun,
}
impl Graph {
    pub fn new(nodes: Vec<(String, Operation)>, required_checks: Vec<String>) -> Result<Self, String> {
        if nodes.is_empty() || nodes.len() > 512 || required_checks.len() > 512 {
            return Err("graph size exceeds bounds".into());
        }
        let mut map = BTreeMap::new();
        for (id, op) in nodes {
            if id.len() > 128 || op.dependencies().iter().any(|dep| dep.len() > 128) {
                return Err("node identifier too long".into());
            }
            if id.trim().is_empty() || map.insert(id.clone(), op).is_some() {
                return Err(format!("empty or duplicate node: {id}"));
            }
        }
        let mut order = Vec::new();
        let mut done = BTreeSet::new();
        for (id, op) in &map {
            for dep in op.dependencies() {
                if !map.contains_key(dep) {
                    return Err(format!("{id}: missing dependency {dep}"));
                }
            }
        }
        while done.len() < map.len() {
            let ready: Vec<String> = map
                .iter()
                .filter(|(id, op)| !done.contains(*id) && op.dependencies().iter().all(|d| done.contains(*d)))
                .map(|(id, _)| id.clone())
                .collect();
            if ready.is_empty() {
                return Err("dependency cycle".into());
            }
            for id in ready {
                done.insert(id.clone());
                order.push(id);
            }
        }
        for (id, op) in &map {
            let require = |dep: &str, expected: Unit| -> Result<(), String> {
                if map.get(dep).ok_or_else(|| format!("{id}: missing dependency {dep}"))?.unit() != expected {
                    Err(format!("{id}: wrong unit for {dep}"))
                } else {
                    Ok(())
                }
            };
            match op {
                Operation::Input(q) if !q.value.is_finite() => return Err(format!("{id}: non-finite input")),
                Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio }
                | Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio } => {
                    require(load, Unit::Newton)?;
                    require(length, Unit::Metre)?;
                    require(modulus, Unit::Pascal)?;
                    require(deflection, Unit::Metre)?;
                    require(bore_ratio, Unit::Ratio)?;
                }
                Operation::MultiplyRatio { source, ratio } => {
                    require(source, Unit::Metre)?;
                    require(ratio, Unit::Ratio)?;
                }
                Operation::Scale { source, factor } => {
                    require(source, Unit::Metre)?;
                    if !factor.is_finite() || *factor <= 0.0 {
                        return Err(format!("{id}: invalid scale"));
                    }
                }
                _ => (),
            }
        }
        if required_checks.is_empty() {
            return Err("mandatory check manifest is empty".into());
        }
        let mut unique_checks = BTreeSet::new();
        for id in &required_checks {
            if !unique_checks.insert(id.clone())
                || !matches!(map.get(id), Some(Operation::ShaftDiameter { .. } | Operation::SupportedShaftDiameter { .. }))
            {
                return Err(format!("invalid mandatory shaft check: {id}"));
            }
        }
        // Every shaft operation requires a corresponding check; omission is not acceptance.
        for (id, op) in &map {
            if matches!(op, Operation::ShaftDiameter { .. } | Operation::SupportedShaftDiameter { .. }) && !unique_checks.contains(id) {
                return Err(format!("shaft check missing: {id}"));
            }
        }
        let mut graph = Self { required_checks, nodes: map, order, values: BTreeMap::new(), revision: 0 };
        let all: BTreeSet<String> = graph.order.iter().cloned().collect();
        graph.recompute(&all)?;
        if graph.check_all() != Check::Pass {
            return Err("initial mandatory checks not passed".into());
        }
        Ok(graph)
    }
    fn recompute(&mut self, dirty: &BTreeSet<String>) -> Result<(), String> {
        for id in &self.order {
            if !dirty.contains(id) {
                continue;
            }
            let op = self.nodes.get(id).ok_or_else(|| format!("missing node {id}"))?;
            let value = |key: &str| self.values.get(key).map(|q| q.value).ok_or_else(|| format!("missing value {key}"));
            let q = match op {
                Operation::Input(q) => *q,
                Operation::MultiplyRatio { source, ratio } => {
                    let (a, b) = (value(source)?, value(ratio)?);
                    let product = a * b;
                    if a != 0.0 && b != 0.0 && product == 0.0 {
                        return Err(format!("{id}: multiplication underflow"));
                    }
                    Quantity::new(product, Unit::Metre)
                }
                Operation::Scale { source, factor } => {
                    let source_value = value(source)?;
                    let product = source_value * factor;
                    if source_value != 0.0 && product == 0.0 {
                        return Err(format!("{id}: multiplication underflow"));
                    }
                    Quantity::new(product, Unit::Metre)
                }
                Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio }
                | Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio } => {
                    let (f, l, e, y, k) = (value(load)?, value(length)?, value(modulus)?, value(deflection)?, value(bore_ratio)?);
                    // Conservative explicit numeric domain, not a claim of physical applicability.
                    if !(1e-6..=1e9).contains(&f)
                        || !(1e-4..=1e2).contains(&l)
                        || !(1e6..=1e13).contains(&e)
                        || !(1e-9..=1.0).contains(&y)
                        || !(0.0..=0.95).contains(&k)
                    {
                        return Err(format!("{id}: outside documented numeric domain"));
                    }
                    let coefficient = if matches!(op, Operation::SupportedShaftDiameter { .. }) { 4.0 } else { 64.0 };
                    Quantity::new((coefficient * f * l.powi(3) / (3.0 * std::f64::consts::PI * e * y * (1.0 - k.powi(4)))).powf(0.25), Unit::Metre)
                }
            };
            if !q.value.is_finite() || (q.value != 0.0 && !q.value.is_normal()) {
                return Err(format!("{id}: non-finite result"));
            }
            self.values.insert(id.clone(), q);
        }
        Ok(())
    }
    /// Restore an informational generation only after fully validating the graph definition.
    /// Document revisions and native measurements must still be checked independently.
    pub fn new_at_revision(nodes: Vec<(String, Operation)>, required_checks: Vec<String>, revision: u64) -> Result<Self, String> {
        let mut graph = Self::new(nodes, required_checks)?;
        graph.revision = revision;
        Ok(graph)
    }
    pub fn get(&self, id: &str) -> Option<Quantity> {
        self.values.get(id).copied()
    }
    /// Tests checked shaft binding identity, not geometry or physical applicability.
    pub fn checked_shaft_matches(&self, diameter: &str, length: &str, bore_ratio: &str) -> bool {
        self.required_checks.iter().any(|id| id == diameter)
            && matches!(self.nodes.get(diameter), Some(Operation::ShaftDiameter { length: l, bore_ratio: r, .. } | Operation::SupportedShaftDiameter { length: l, bore_ratio: r, .. }) if l == length && r == bore_ratio)
    }
    /// Return an owned definition; reconstructing it requires `Graph::new` validation.
    pub fn definition(&self) -> Vec<(String, Operation)> {
        self.nodes.iter().map(|(id, op)| (id.clone(), op.clone())).collect()
    }
    pub fn required_checks(&self) -> &[String] {
        &self.required_checks
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Screen a vector of independent loads for one supported-beam operation.
    /// This returns diameters only; it does not construct candidates, recompute downstream
    /// nodes, modify a graph or establish native CAD/physical validity.
    pub fn screen_supported_loads(&self, revision: u64, diameter_node: &str, load_node: &str, loads: &[f64]) -> Result<Vec<Option<f64>>, String> {
        if revision != self.revision {
            return Err("revision conflict".into());
        }
        if loads.len() > 1_000_000 {
            return Err("too many screening inputs".into());
        }
        if self.required_checks.len() != 1 || self.required_checks[0] != diameter_node || self.check_all() != Check::Pass {
            return Err("screen requires exactly one passing mandatory shaft check".into());
        }
        let Some(Operation::Input(Quantity { unit: Unit::Newton, .. })) = self.nodes.get(load_node) else {
            return Err("load must name a force input".into());
        };
        let Some(Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio }) = self.nodes.get(diameter_node) else {
            return Err("unsupported shaft operation".into());
        };
        if load != load_node {
            return Err("load is not bound to checked shaft".into());
        }
        let read = |id: &str| self.get(id).map(|q| q.value).ok_or_else(|| format!("missing value {id}"));
        let (l, e, y, k) = (read(length)?, read(modulus)?, read(deflection)?, read(bore_ratio)?);
        if !(1e-4..=1e2).contains(&l) || !(1e6..=1e13).contains(&e) || !(1e-9..=1.0).contains(&y) || !(0.0..=0.95).contains(&k) {
            return Err("outside numeric domain".into());
        }
        Ok(loads
            .iter()
            .map(|&f| {
                if !(1e-6..=1e9).contains(&f) {
                    return None;
                }
                let d = (4.0 * f * l.powi(3) / (3.0 * std::f64::consts::PI * e * y * (1.0 - k.powi(4)))).powf(0.25);
                let inner = d * k;
                let inertia = std::f64::consts::PI * (d.powi(4) - inner.powi(4)) / 64.0;
                let actual = f * l * l * l / (48.0 * e * inertia);
                if !d.is_normal()
                    || d <= 0.0
                    || !inertia.is_normal()
                    || inertia <= 0.0
                    || !actual.is_normal()
                    || actual <= 0.0
                    || actual > y * (1.0 + 1e-12)
                {
                    None
                } else {
                    Some(d)
                }
            })
            .collect())
    }
    /// Prepare a detached candidate; this does not change or verify a CAD document.
    /// The caller must bind and verify native geometry within one shared CAD/graph transaction.
    pub fn prepare(&self, expected_revision: u64, id: &str, value: Quantity) -> Result<Candidate, String> {
        if expected_revision != self.revision {
            return Err("revision conflict".into());
        }
        let old = match self.nodes.get(id) {
            Some(Operation::Input(q)) => *q,
            _ => return Err("unknown or non-input node".into()),
        };
        if value.unit != old.unit || !value.value.is_finite() {
            return Err("invalid input unit or value".into());
        }
        if value == old {
            let check = self.check_all();
            if check != Check::Pass {
                return Err(format!("mandatory shaft check: {check:?}"));
            }
            return Ok(Candidate {
                graph: self.clone(),
                receipt: Receipt { revision: self.revision, recomputed: vec![], shaft_deflection_check: check },
            });
        }
        let mut candidate = self.clone();
        candidate.nodes.insert(id.to_string(), Operation::Input(value));
        let mut dirty = BTreeSet::from([id.to_string()]);
        for node in &candidate.order {
            if candidate.nodes.get(node).ok_or_else(|| format!("missing node {node}"))?.dependencies().iter().any(|dep| dirty.contains(*dep)) {
                dirty.insert(node.clone());
            }
        }
        candidate.recompute(&dirty)?;
        let check = candidate.check_all();
        if check != Check::Pass {
            return Err(format!("mandatory shaft check: {check:?}"));
        }
        candidate.revision = candidate.revision.checked_add(1).ok_or("revision overflow")?;
        let receipt = Receipt {
            revision: candidate.revision,
            recomputed: candidate.order.iter().filter(|id| dirty.contains(*id)).cloned().collect(),
            shaft_deflection_check: check,
        };
        Ok(Candidate { graph: candidate, receipt })
    }
    /// Arithmetic cross-check using the same beam theory; not physical verification.
    pub fn check_all(&self) -> Check {
        if self.required_checks.is_empty() {
            return Check::Unknown;
        }
        for id in &self.required_checks {
            let Some(op) = self.nodes.get(id) else {
                return Check::Unknown;
            };
            if let Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio }
            | Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio } = op
            {
                let Some(d) = self.get(id).map(|q| q.value) else {
                    return Check::Unknown;
                };
                let (f, l, e, limit, k) = (
                    match self.get(load) {
                        Some(q) => q.value,
                        None => return Check::Unknown,
                    },
                    match self.get(length) {
                        Some(q) => q.value,
                        None => return Check::Unknown,
                    },
                    match self.get(modulus) {
                        Some(q) => q.value,
                        None => return Check::Unknown,
                    },
                    match self.get(deflection) {
                        Some(q) => q.value,
                        None => return Check::Unknown,
                    },
                    match self.get(bore_ratio) {
                        Some(q) => q.value,
                        None => return Check::Unknown,
                    },
                );
                let inner = d * k;
                let inertia = std::f64::consts::PI * (d.powi(4) - inner.powi(4)) / 64.0;
                let divisor = if matches!(op, Operation::SupportedShaftDiameter { .. }) { 48.0 } else { 3.0 };
                let actual = f * l * l * l / (divisor * e * inertia);
                if !d.is_normal() || d <= 0.0 || !inertia.is_normal() || inertia <= 0.0 || !actual.is_normal() || actual <= 0.0 {
                    return Check::Unknown;
                }
                if actual > limit * (1.0 + 1e-12) {
                    return Check::Fail;
                }
            } else {
                return Check::Unknown;
            }
        }
        Check::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supported_load_screen_matches_full_candidates_and_refuses_invalid_inputs() {
        let mut n = nodes();
        if let Some((_, op)) = n.iter_mut().find(|(id, _)| id == "diameter") {
            *op = Operation::SupportedShaftDiameter {
                load: "load".into(),
                length: "length".into(),
                modulus: "modulus".into(),
                deflection: "limit".into(),
                bore_ratio: "ratio".into(),
            };
        }
        let g = Graph::new(n, vec!["diameter".into()]).unwrap();
        let loads: Vec<f64> = (0..10_000).map(|i| 1000.0 + f64::from(i) * 0.3).chain([0.0, f64::NAN, f64::INFINITY, 1e10]).collect();
        let values = g.screen_supported_loads(0, "diameter", "load", &loads).unwrap();
        for (load, screen) in loads.iter().zip(values) {
            match (g.prepare(0, "load", Quantity::new(*load, Unit::Newton)), screen) {
                (Ok(c), Some(v)) => assert_eq!(c.graph().get("diameter").unwrap().value, v),
                (Err(_), None) => {}
                _ => panic!("screen and candidate disagree for {load}"),
            }
        }
        assert!(g.screen_supported_loads(1, "diameter", "load", &loads).is_err());
        assert!(g.screen_supported_loads(0, "diameter", "length", &loads).is_err());
    }
    fn q(v: f64, u: Unit) -> Operation {
        Operation::Input(Quantity::new(v, u))
    }
    fn nodes() -> Vec<(String, Operation)> {
        vec![
            ("load".into(), q(1000., Unit::Newton)),
            ("length".into(), q(0.15, Unit::Metre)),
            ("modulus".into(), q(210e9, Unit::Pascal)),
            ("limit".into(), q(0.000005, Unit::Metre)),
            ("ratio".into(), q(0.5, Unit::Ratio)),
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
            ("unrelated".into(), q(7., Unit::Metre)),
        ]
    }
    fn fixture() -> Graph {
        Graph::new(nodes(), vec!["diameter".into()]).unwrap()
    }
    #[test]
    fn prepares_without_mutation_and_recomputes() {
        let g = fixture();
        let c = g.prepare(0, "load", Quantity::new(2000., Unit::Newton)).unwrap();
        assert!((g.get("diameter").unwrap().value - 0.069463316).abs() < 1e-8);
        assert!((c.graph.get("diameter").unwrap().value - 0.08260627).abs() < 1e-8);
        assert_eq!(c.receipt.shaft_deflection_check, Check::Pass);
        assert!(!c.receipt.recomputed.contains(&"unrelated".into()));
        assert!(c.receipt.recomputed.contains(&"bore".into()));
    }
    #[test]
    fn checked_shaft_binding_requires_matching_node_and_dependencies() {
        let graph = fixture();
        assert!(graph.checked_shaft_matches("diameter", "length", "ratio"));
        assert!(!graph.checked_shaft_matches("bore", "length", "ratio"));
        assert!(!graph.checked_shaft_matches("diameter", "unrelated", "ratio"));
        assert!(!graph.checked_shaft_matches("diameter", "length", "unrelated"));
        assert!(!graph.checked_shaft_matches("missing", "length", "ratio"));
    }
    #[test]
    fn hundred_node_incremental_update_matches_fresh_graph() {
        let mut n = nodes();
        let mut source = "unrelated".to_string();
        for i in 0..20 {
            let id = format!("dependent{i:02}");
            n.push((id.clone(), Operation::Scale { source, factor: 1.1 }));
            source = id;
        }
        for i in 0..72 {
            n.push((format!("independent{i:02}"), q(i as f64 + 1.0, Unit::Metre)));
        }
        assert_eq!(n.len(), 100);
        let graph = Graph::new(n.clone(), vec!["diameter".into()]).unwrap();
        let candidate = graph.prepare(0, "unrelated", Quantity::new(8.0, Unit::Metre)).unwrap();
        n.iter_mut().find(|(id, _)| id == "unrelated").unwrap().1 = q(8.0, Unit::Metre);
        let fresh = Graph::new(n, vec!["diameter".into()]).unwrap();
        assert_eq!(candidate.receipt.recomputed.len(), 21);
        for id in &graph.order {
            assert_eq!(candidate.graph.get(id), fresh.get(id));
            let affected = id == "unrelated" || id.starts_with("dependent");
            assert_eq!(candidate.receipt.recomputed.contains(id), affected);
            if !affected {
                assert_eq!(candidate.graph.get(id), graph.get(id));
            }
        }
    }
    #[test]
    fn graph_input_limits_are_enforced() {
        let mut too_many = nodes();
        for n in 0..513 {
            too_many.push((format!("extra{n}"), q(1., Unit::Metre)));
        }
        assert!(Graph::new(too_many, vec!["diameter".into()]).is_err());
        let mut too_long = nodes();
        too_long[0].0 = "a".repeat(129);
        assert!(Graph::new(too_long, vec!["diameter".into()]).is_err());
    }
    #[test]
    fn restored_graph_generation_increments_and_rejects_overflow() {
        let graph = Graph::new_at_revision(nodes(), vec!["diameter".into()], 7).unwrap();
        let next = graph.prepare(7, "load", Quantity::new(2000.0, Unit::Newton)).unwrap();
        assert_eq!(next.graph().revision(), 8);
        assert!(graph.prepare(6, "load", Quantity::new(2000.0, Unit::Newton)).is_err());
        let max = Graph::new_at_revision(nodes(), vec!["diameter".into()], u64::MAX).unwrap();
        assert!(max.prepare(u64::MAX, "load", Quantity::new(2000.0, Unit::Newton)).is_err());
    }

    #[test]
    fn supported_center_load_has_half_the_cantilever_diameter() {
        let original = nodes();
        let cantilever = Graph::new(original.clone(), vec!["diameter".into()]).unwrap();
        let mut supported_nodes = original;
        let op = &mut supported_nodes.iter_mut().find(|(id, _)| id == "diameter").unwrap().1;
        if let Operation::ShaftDiameter { load, length, modulus, deflection, bore_ratio } = op.clone() {
            *op = Operation::SupportedShaftDiameter { load, length, modulus, deflection, bore_ratio };
        } else {
            panic!("shaft fixture changed")
        }
        let supported = Graph::new(supported_nodes, vec!["diameter".into()]).unwrap();
        assert!((supported.get("diameter").unwrap().value / cantilever.get("diameter").unwrap().value - 0.5).abs() < 1e-12);
        assert_eq!(supported.check_all(), Check::Pass);
        assert!(supported.checked_shaft_matches("diameter", "length", "ratio"));
    }

    #[test]
    fn manifest_is_mandatory_and_complete() {
        assert!(Graph::new(nodes(), vec![]).is_err());
        assert!(Graph::new(nodes(), vec!["missing".into()]).is_err());
        assert!(Graph::new(nodes(), vec!["diameter".into(), "diameter".into()]).is_err());
    }
    #[test]
    fn noop_does_not_bypass_checks() {
        let mut g = fixture();
        g.values.insert("diameter".into(), Quantity::new(0.001, Unit::Metre));
        assert_eq!(g.check_all(), Check::Fail);
        assert!(g.prepare(0, "load", Quantity::new(1000., Unit::Newton)).is_err());
    }
    #[test]
    fn rejects_numeric_extremes_and_wrong_units() {
        let g = fixture();
        for v in [0., -1., 1e-300, 1e300, f64::NAN, f64::INFINITY] {
            assert!(g.prepare(0, "load", Quantity::new(v, Unit::Newton)).is_err());
        }
        assert!(g.prepare(1, "load", Quantity::new(1., Unit::Newton)).is_err());
        assert!(g.prepare(0, "load", Quantity::new(1., Unit::Metre)).is_err());
    }
    #[test]
    fn rejects_invalid_graphs() {
        assert!(Graph::new(vec![("a".into(), Operation::Scale { source: "b".into(), factor: 1. })], vec!["a".into()]).is_err());
        assert!(
            Graph::new(
                vec![
                    ("a".into(), Operation::Scale { source: "b".into(), factor: 1. }),
                    ("b".into(), Operation::Scale { source: "a".into(), factor: 1. })
                ],
                vec!["a".into()]
            )
            .is_err()
        );
        let mut n = nodes();
        n[0].1 = q(1000., Unit::Metre);
        assert!(Graph::new(n, vec!["diameter".into()]).is_err());
    }
    #[test]
    fn bore_ratio_propagates() {
        let g = fixture();
        let c = g.prepare(0, "ratio", Quantity::new(0.25, Unit::Ratio)).unwrap();
        assert!((c.graph.get("bore").unwrap().value - c.graph.get("diameter").unwrap().value * 0.25).abs() < 1e-14);
    }
    #[test]
    fn initial_invalid_state_refused() {
        let mut n = nodes();
        n[0].1 = q(1e300, Unit::Newton);
        assert!(Graph::new(n, vec!["diameter".into()]).is_err());
    }
    #[test]
    fn zero_or_infinite_intermediate_never_passes() {
        let mut g = fixture();
        g.values.insert("diameter".into(), Quantity::new(1e100, Unit::Metre));
        assert_ne!(g.check_all(), Check::Pass);
        g.values.insert("diameter".into(), Quantity::new(1e-300, Unit::Metre));
        assert_ne!(g.check_all(), Check::Pass);
    }
}
