//! Shared data contract for machine-making capability assessment.
//! Declared supply is not proof of physical capability.
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Supply {
    /// Externally verified or declared available capability; caller records the evidence separately.
    Available,
    /// Explicitly purchased input; counts as a supply boundary, not internal self-sufficiency.
    Purchased,
    /// Requires every listed dependency. Empty dependency lists are refused.
    Make(Vec<String>),
    /// Capability has not been established.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub declared_ready_with_purchases: bool,
    pub declared_internal_closure: bool,
    pub purchased: BTreeSet<String>,
    pub missing: BTreeSet<String>,
    /// Ordered cycle path, with the first identifier repeated at the end.
    pub cycles: Vec<Vec<String>>,
}

