//! Geometry-independent preparation of an assembly BOM row.
use std::collections::BTreeMap;
use crate::{add_up, in_one, Amount, Quantity};

#[derive(Debug, PartialEq)]
pub struct GatheredRow {
    pub components: Vec<u64>,
    pub count: u64,
    pub paths: Vec<Vec<u64>>,
    pub inside: Vec<usize>,
    pub quantity: Quantity,
    pub each_quantity: Option<Quantity>,
}

/// Gather exactly the placements belonging to a document BOM row.
/// `amount` returns None for an untyped placement, Some(None) for an invalid quantity.
pub fn gather<E>(
    entries: &[E], kids: &[Vec<usize>], paths: &mut [Vec<u64>], members: &[usize], per: u64,
    mut identity: impl FnMut(&E) -> (u64, Option<usize>),
    mut amount: impl FnMut(u64) -> Option<Option<Amount>>,
) -> Option<GatheredRow> {
    let listed: Vec<&E> = members.iter().filter_map(|&i| entries.get(i)).collect();
    if listed.is_empty() { return None; }
    let info: Vec<(u64, Option<usize>, Option<Option<Amount>>)> = listed.iter().map(|entry| {
        let (component, kit) = identity(entry); (component, kit, amount(component))
    }).collect();
    let mut components: Vec<u64> = info.iter().map(|(id, _, _)| *id).collect();
    components.sort_unstable(); components.dedup();
    let count = info.len() as u64;
    let mut taken: Vec<Vec<u64>> = members.iter().filter_map(|&i| paths.get_mut(i).map(std::mem::take)).filter(|p| !p.is_empty()).collect();
    taken.sort_unstable();
    let inside = members.iter().flat_map(|&i| kids.get(i).into_iter().flatten().copied()).collect();
    let quantity = add_up(info.iter().map(|(_, _, value)| value.as_ref()));
    let each_quantity = (per > 1).then(|| {
        let mut by_parent: BTreeMap<Option<usize>, Vec<Option<&Option<Amount>>>> = BTreeMap::new();
        for (_, kit, value) in &info { by_parent.entry(*kit).or_default().push(value.as_ref()); }
        in_one(quantity, by_parent.into_values())
    });
    Some(GatheredRow { components, count, paths: taken, inside, quantity, each_quantity })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn row_gathers_duplicate_parts_paths_and_per_parent_quantity() {
        let entries = [(9,Some(0)),(3,Some(1)),(9,Some(1))];
        let kids = vec![vec![3],vec![],vec![4]]; let mut paths = vec![vec![20],vec![10],vec![30]];
        let result = gather(&entries,&kids,&mut paths,&[0,1,2],2,|e|*e,|_|Some(Some(Amount::Pieces(2.0)))).unwrap();
        assert_eq!(result.components,vec![3,9]); assert_eq!(result.paths,vec![vec![10],vec![20],vec![30]]);
        assert_eq!(result.count,3); assert_eq!(result.inside,vec![3,4]);
        assert_eq!(result.quantity,Quantity::Pieces(6.0)); assert_eq!(result.each_quantity,Some(Quantity::Unknown(crate::Uncounted::Mixed)));
        assert!(paths.iter().all(Vec::is_empty));
    }
}

/// Borrowed component data needed to populate a BOM row.
pub struct ComponentMetadata<'a> {
    pub name: &'a str,
    pub part_number: Option<&'a str>,
    pub description: Option<&'a str>,
    pub revision: Option<&'a str>,
    pub finish: Option<&'a str>,
    pub properties: &'a BTreeMap<String, String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RowMetadata {
    pub names: Vec<String>,
    pub part_number: String,
    pub description: String,
    pub revision: String,
    pub finish: String,
    pub properties: BTreeMap<String, String>,
}

/// Merge component properties in document order with SolidCraft's first-value and finish rules.
pub fn metadata<'a>(components: &[u64], mut lookup: impl FnMut(u64) -> Option<ComponentMetadata<'a>>) -> RowMetadata {
    let mut out = RowMetadata { names: Vec::new(), part_number: String::new(), description: String::new(), revision: String::new(), finish: String::new(), properties: BTreeMap::new() };
    let mut first = true;
    let mut explicit_finish = None;
    for item in components.iter().filter_map(|&id| lookup(id)) {
        if first { out.part_number = item.part_number.unwrap_or_default().to_string(); first = false; }
        if !out.names.iter().any(|name| name == item.name) { out.names.push(item.name.to_string()); }
        if out.description.is_empty() { out.description = item.description.unwrap_or_default().to_string(); }
        if out.revision.is_empty() { out.revision = item.revision.unwrap_or_default().to_string(); }
        for (key, value) in item.properties { out.properties.entry(key.clone()).or_insert_with(|| value.clone()); }
        if explicit_finish.is_none() { explicit_finish = item.finish; }
    }
    out.finish = explicit_finish.map(str::to_string).or_else(|| out.properties.get("finish").filter(|f| !f.is_empty()).cloned()).unwrap_or_default();
    out
}
