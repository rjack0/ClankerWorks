//! Capability dependency screening. An available or purchased node is an explicit boundary,
//! not evidence of physical performance. Manufacturing, cost and source verification remain open.
use std::collections::{BTreeMap, BTreeSet};

pub use solidcraft_machines_api::{Assessment, Supply};

#[derive(Clone, Debug)]
pub struct CapabilityGraph {
    nodes: BTreeMap<String, Supply>,
}

impl CapabilityGraph {
    pub fn new(nodes: Vec<(String, Supply)>) -> Result<Self, String> {
        if nodes.len() > 10_000 {
            return Err("capability graph exceeds 10000 nodes".into());
        }
        let mut map = BTreeMap::new();
        for (id, supply) in nodes {
            if id.trim().is_empty() || id.len() > 128 {
                return Err("invalid capability identifier".into());
            }
            if let Supply::Make(deps) = &supply {
                if deps.is_empty() || deps.len() > 256 || deps.iter().any(|d| d.trim().is_empty() || d.len() > 128) {
                    return Err(format!("{id}: invalid dependency list"));
                }
                let unique: BTreeSet<_> = deps.iter().collect();
                if unique.len() != deps.len() {
                    return Err(format!("{id}: duplicate dependency"));
                }
            }
            if map.insert(id.clone(), supply).is_some() {
                return Err(format!("duplicate capability {id}"));
            }
        }
        Ok(Self { nodes: map })
    }

    pub fn assess(&self, target: &str) -> Assessment {
        let mut out = Assessment {
            declared_ready_with_purchases: false,
            declared_internal_closure: false,
            purchased: BTreeSet::new(),
            missing: BTreeSet::new(),
            cycles: vec![],
        };
        let mut stack = Vec::new();
        let mut completed = BTreeSet::new();
        self.visit(target, &mut stack, &mut completed, &mut out);
        out.declared_ready_with_purchases = out.missing.is_empty() && out.cycles.is_empty();
        out.declared_internal_closure = out.declared_ready_with_purchases && out.purchased.is_empty();
        out
    }

    fn visit(&self, id: &str, stack: &mut Vec<String>, completed: &mut BTreeSet<String>, out: &mut Assessment) {
        if completed.contains(id) {
            return;
        }
        if stack.len() >= 256 {
            out.missing.insert(format!("dependency depth limit at {id}"));
            return;
        }
        if let Some(start) = stack.iter().position(|n| n == id) {
            let mut cycle = stack[start..].to_vec();
            cycle.push(id.to_string());
            if !out.cycles.contains(&cycle) {
                out.cycles.push(cycle);
            }
            return;
        }
        match self.nodes.get(id) {
            Some(Supply::Available) => {
                completed.insert(id.to_string());
            }
            Some(Supply::Purchased) => {
                out.purchased.insert(id.to_string());
                completed.insert(id.to_string());
            }
            Some(Supply::Unknown) | None => {
                out.missing.insert(id.to_string());
                completed.insert(id.to_string());
            }
            Some(Supply::Make(deps)) => {
                stack.push(id.to_string());
                for dep in deps {
                    self.visit(dep, stack, completed, out);
                }
                stack.pop();
                completed.insert(id.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(id: &str, supply: Supply) -> (String, Supply) {
        (id.into(), supply)
    }
    fn make(ids: &[&str]) -> Supply {
        Supply::Make(ids.iter().map(|s| (*s).into()).collect())
    }
    #[test]
    fn gaps_and_purchases_do_not_become_internal_closure() {
        let graph = CapabilityGraph::new(vec![
            n("shaft", make(&["turning", "steel", "inspection"])),
            n("turning", Supply::Available),
            n("steel", Supply::Purchased),
            n("inspection", Supply::Unknown),
        ])
        .unwrap();
        let a = graph.assess("shaft");
        assert!(!a.declared_ready_with_purchases && !a.declared_internal_closure);
        assert_eq!(a.missing, BTreeSet::from(["inspection".into()]));
        assert_eq!(a.purchased, BTreeSet::from(["steel".into()]));
    }
    #[test]
    fn detects_cycle_and_explicit_purchase_breaks_it() {
        let cyclic = CapabilityGraph::new(vec![n("lathe", make(&["spindle"])), n("spindle", make(&["lathe"]))]).unwrap().assess("lathe");
        assert!(!cyclic.declared_ready_with_purchases);
        assert_eq!(cyclic.cycles, vec![vec!["lathe".to_string(), "spindle".into(), "lathe".into()]]);
        let purchased = CapabilityGraph::new(vec![n("lathe", make(&["spindle"])), n("spindle", Supply::Purchased)]).unwrap().assess("lathe");
        assert!(purchased.declared_ready_with_purchases && !purchased.declared_internal_closure);
    }
    #[test]
    fn reports_absent_nodes_and_rejects_empty_dependencies() {
        let graph = CapabilityGraph::new(vec![n("shaft", make(&["turning"]))]).unwrap();
        assert_eq!(graph.assess("shaft").missing, BTreeSet::from(["turning".into()]));
        assert!(CapabilityGraph::new(vec![n("shaft", make(&[]))]).is_err());
        assert!(CapabilityGraph::new(vec![n("shaft", make(&["a", "a"]))]).is_err());
    }
    #[test]
    fn excessive_dependency_depth_is_non_pass() {
        let mut nodes = Vec::new();
        for i in 0..300 {
            nodes.push((format!("n{i}"), Supply::Make(vec![format!("n{}", i + 1)])));
        }
        nodes.push(("n300".into(), Supply::Available));
        let assessment = CapabilityGraph::new(nodes).unwrap().assess("n0");
        assert!(!assessment.declared_ready_with_purchases);
        assert!(assessment.missing.iter().any(|s| s.contains("depth limit")));
    }

    #[test]
    fn verified_declared_capabilities_can_close_without_purchases() {
        let graph = CapabilityGraph::new(vec![
            n("shaft", make(&["turning", "inspection"])),
            n("turning", Supply::Available),
            n("inspection", Supply::Available),
        ])
        .unwrap();
        assert!(graph.assess("shaft").declared_internal_closure);
    }
}
