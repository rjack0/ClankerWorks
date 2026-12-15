//! Exact kit identity and level grouping used by the document assembly BOM.
use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// Give each entry its recursive kit identity. Children refer to later entries, as in the document walk.
pub fn kits<E, Part: Eq + Hash, Kind: Eq + Hash>(
    entries: &[E],
    kids: &[Vec<usize>],
    mut key_of: impl FnMut(&E) -> (Option<Part>, Kind),
) -> Vec<u32> {
    let mut kit_ids: HashMap<Vec<u32>, u32> = HashMap::new();
    let mut placed_ids: HashMap<(Option<Part>, Kind, u32), u32> = HashMap::new();
    let mut placed = vec![0u32; entries.len()];
    let mut kits = vec![0u32; entries.len()];
    for (i, entry) in entries.iter().enumerate().rev() {
        let mut held: Vec<u32> = kids.get(i).into_iter().flatten().filter_map(|&k| placed.get(k).copied()).collect();
        held.sort_unstable();
        let next = kit_ids.len() as u32;
        let kit = *kit_ids.entry(held).or_insert(next);
        let next = placed_ids.len() as u32;
        let (part, kind) = key_of(entry);
        if let (Some(k), Some(p)) = (kits.get_mut(i), placed.get_mut(i)) {
            *k = kit;
            *p = *placed_ids.entry((part, kind, kit)).or_insert(next);
        }
    }
    kits
}

/// Group the requested entries in key order, retaining original order within each group.
pub fn group_indices<E, Key: Ord>(
    entries: &[E], at: &[usize], kits: &[u32],
    mut key_of: impl FnMut(&E, u32) -> Option<Key>,
) -> Vec<Vec<usize>> {
    let mut grouped: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
    for &i in at {
        let Some(entry) = entries.get(i) else { continue };
        let Some(key) = key_of(entry, kits.get(i).copied().unwrap_or_default()) else { continue };
        grouped.entry(key).or_default().push(i);
    }
    grouped.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_kit_identity_tracks_parts_types_and_multiplicity() {
        // Entries 0 and 1 both hold one A; entry 2 holds two As; 3 and 4 differ in type.
        let entries = [("root",0),("root",0),("root",0),("A",0),("A",1),("A",0),("A",0)];
        let kids = vec![vec![3],vec![5],vec![5,6],vec![],vec![],vec![],vec![]];
        let ids = kits(&entries,&kids,|&(part,kind)|(Some(part),kind));
        assert_eq!(ids[0],ids[1]); assert_ne!(ids[0],ids[2]);
        let different_type = kits(&entries,&[vec![3],vec![4]],|&(part,kind)|(Some(part),kind));
        assert_ne!(different_type[0],different_type[1]);
    }
    #[test]
    fn grouping_is_ordered_and_skips_missing_entries_and_keys() {
        let entries=[Some("b"),Some("a"),Some("b"),None];
        let got=group_indices(&entries,&[2,3,1,99,0],&[],|entry,kit|entry.map(|part|(part,kit)));
        assert_eq!(got,vec![vec![1],vec![2,0]]);
    }
}
