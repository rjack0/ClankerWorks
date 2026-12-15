//! Assembly occurrence walk shared with SolidCraft's document BOM.
use crate::{classify, ListingHolds, ListingShape, ListingType, ListingView, ListingWalk};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement { pub occurrence: u64, pub component: u64, pub kind: ListingType }
#[derive(Clone, Copy, Debug, Default)]
pub struct ComponentFacts { pub contents: bool, pub bodies: bool, pub numbered: bool, pub switched_off: bool }
#[derive(Clone, Copy, Debug)]
pub struct WalkRequest { pub source: u64, pub view: ListingView, pub fold: bool, pub purchased_contents: bool, pub suppressed_parts: bool, pub members: bool, pub max_depth: usize, pub max_placements: usize }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry { pub component: u64, pub kind: ListingType, pub holds: ListingHolds, pub kit: Option<usize> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitExceeded;

/// Walk placements in the same order as the document's assembly BOM, collecting paths only when requested.
/// `contents` fills a reusable buffer; `facts` reads component state from the document snapshot.
pub fn walk(
    request: WalkRequest,
    mut contents: impl FnMut(u64, &mut Vec<Placement>),
    mut facts: impl FnMut(u64) -> ComponentFacts,
) -> Result<(Vec<Entry>, Vec<Vec<u64>>), LimitExceeded> {
    struct Frame { component: u64, depth: usize, path: Vec<u64>, walk: ListingWalk, kit: Option<usize> }
    let mut entries = Vec::new();
    let mut paths = Vec::new();
    let mut visited = 0usize;
    let mut children = Vec::new();
    let mut stack = vec![Frame { component: request.source, depth: 0, path: Vec::new(), walk: ListingWalk::Listed, kit: None }];
    while let Some(frame) = stack.pop() {
        children.clear();
        contents(frame.component, &mut children);
        for placed in &children {
            visited = visited.checked_add(1).ok_or(LimitExceeded)?;
            if frame.depth >= request.max_depth || visited > request.max_placements { return Err(LimitExceeded); }
            let (view, folds) = match frame.kit {
                Some(_) if request.view == ListingView::AllLevels => (ListingView::AllLevels, false),
                Some(_) => (ListingView::PartsOnly, false),
                None => (request.view, request.fold),
            };
            let fact = facts(placed.component);
            let shape = ListingShape { contents: fact.contents, bodies: fact.bodies, folded: folds && fact.numbered, open_purchased: request.purchased_contents, off: !request.suppressed_parts && fact.switched_off };
            let step = classify(view, frame.walk, placed.kind, shape);
            let path = if request.members { [frame.path.as_slice(), &[placed.occurrence]].concat() } else { Vec::new() };
            let here = entries.len();
            if step.row { entries.push(Entry { component: placed.component, kind: placed.kind, holds: step.holds, kit: frame.kit }); paths.push(path.clone()); }
            if let Some(walk) = step.inside {
                let kit = if step.kit { Some(here) } else { frame.kit };
                stack.push(Frame { component: placed.component, depth: frame.depth + 1, path, walk, kit });
            }
        }
    }
    Ok((entries, paths))
}
