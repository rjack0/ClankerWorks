//! Standalone, std-only assembly BOM built from the original document's extracted rules.
use std::collections::{BTreeMap, HashMap};
use crate::{Amount, ListingType, ListingView, Quantity, grouping, row, walker};

#[derive(Clone, Debug, Default)]
pub struct Component {
    pub id: u64,
    pub name: String,
    pub part_number: Option<String>,
    pub description: Option<String>,
    pub revision: Option<String>,
    pub finish: Option<String>,
    pub properties: BTreeMap<String, String>,
    pub has_bodies: bool,
    /// Matches the document's switched-off test, not merely a suppressed feature flag.
    pub switched_off: bool,
    /// None: no authored quantity; Some(None): a quantity that failed to evaluate.
    pub amount: Option<Option<Amount>>,
}
#[derive(Clone, Copy, Debug)]
pub struct Occurrence { pub id: u64, pub parent: u64, pub component: u64, pub kind: ListingType }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group { PartNumber, Definition }
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub source: u64, pub view: ListingView, pub group: Group, pub fold: bool,
    pub purchased_contents: bool, pub suppressed_parts: bool, pub members: bool,
    pub max_depth: usize, pub max_placements: usize,
}
#[derive(Debug, PartialEq)]
pub struct Row {
    pub item: u32, pub kind: ListingType, pub components: Vec<u64>, pub names: Vec<String>,
    pub part_number: String, pub description: String, pub revision: String, pub finish: String,
    pub properties: BTreeMap<String, String>, pub count: u64, pub each: u64,
    pub quantity: Quantity, pub each_quantity: Option<Quantity>, pub paths: Vec<Vec<u64>>, pub children: Vec<Row>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ListingError { UnknownSource, PlacementLimit }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Part { Number(String), Definition(u64) }
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key { part: Part, kind: ListingType, kit: u32 }

struct Context<'a> {
    components: &'a BTreeMap<u64, Component>,
    entries: Vec<walker::Entry>, kids: Vec<Vec<usize>>, kits: Vec<u32>,
}
impl Context<'_> {
    fn part(&self, id: u64, group: Group) -> Option<Part> {
        let c = self.components.get(&id)?;
        Some(match (&c.part_number,group) { (Some(n),Group::PartNumber) => Part::Number(n.clone()), _ => Part::Definition(id) })
    }
    fn level(&self, paths: &mut [Vec<u64>], at: &[usize], group: Group, under: Group, per: u64) -> Vec<Row> {
        let groups = grouping::group_indices(&self.entries, at, &self.kits, |entry, kit| self.part(entry.component,group).map(|part| Key { part, kind: entry.kind, kit }));
        let mut rows: Vec<Row> = groups.into_iter().filter_map(|members| self.row(paths,&members,under,per)).collect();
        rows.sort_by(|a,b| (a.part_number.is_empty(),&a.part_number,&a.names,&a.components,a.kind).cmp(&(b.part_number.is_empty(),&b.part_number,&b.names,&b.components,b.kind)));
        for (i,r) in (1..).zip(&mut rows) { r.item=i; }
        rows
    }
    fn row(&self, paths: &mut [Vec<u64>], members: &[usize], under: Group, per: u64) -> Option<Row> {
        let first = members.iter().find_map(|&i| self.entries.get(i))?;
        let g = row::gather(&self.entries,&self.kids,paths,members,per,|e|(e.component,e.kit),|id|self.components.get(&id).and_then(|c|c.amount))?;
        let meta = row::metadata(&g.components, |id| { let c=self.components.get(&id)?; Some(row::ComponentMetadata {name:&c.name,part_number:c.part_number.as_deref(),description:c.description.as_deref(),revision:c.revision.as_deref(),finish:c.finish.as_deref(),properties:&c.properties}) });
        let children=self.level(paths,&g.inside,under,under,g.count);
        Some(Row { item:0,kind:first.kind,components:g.components,names:meta.names,part_number:meta.part_number,description:meta.description,revision:meta.revision,finish:meta.finish,properties:meta.properties,count:g.count,each:g.count/per.max(1),quantity:g.quantity,each_quantity:g.each_quantity,paths:g.paths,children })
    }
}

/// List one assembly snapshot. Evaluated mass and item-number persistence are not yet covered.
pub fn list(components: &BTreeMap<u64, Component>, occurrences: &[Occurrence], request: Request) -> Result<Vec<Row>, ListingError> {
    if request.source != 0 && !components.contains_key(&request.source) { return Err(ListingError::UnknownSource); }
    let mut children: HashMap<u64, Vec<walker::Placement>> = HashMap::new();
    for o in occurrences { children.entry(o.parent).or_default().push(walker::Placement { occurrence:o.id, component:o.component, kind:o.kind }); }
    if request.source == 0 && children.is_empty() {
        if let Some(root) = components.get(&0).filter(|c| c.has_bodies) {
            return Ok(vec![Row { item:1, kind:ListingType::Normal, components:vec![0], names:vec![root.name.clone()], part_number:root.part_number.clone().unwrap_or_default(), description:root.description.clone().unwrap_or_default(), revision:root.revision.clone().unwrap_or_default(), finish:root.finish.clone().unwrap_or_default(), properties:BTreeMap::new(), count:1, each:1, quantity:crate::add_up(std::iter::once(root.amount.as_ref())), each_quantity:None, paths:Vec::new(), children:Vec::new() }]);
        }
    }
    let walk_request = walker::WalkRequest { source:request.source,view:request.view,fold:request.fold,purchased_contents:request.purchased_contents,suppressed_parts:request.suppressed_parts,members:request.members,max_depth:request.max_depth,max_placements:request.max_placements };
    let (entries,mut paths)=walker::walk(walk_request,|id,out|out.extend_from_slice(children.get(&id).map(Vec::as_slice).unwrap_or(&[])),|id| {
        let component=components.get(&id);walker::ComponentFacts{contents:children.contains_key(&id),bodies:component.is_some_and(|c|c.has_bodies),numbered:component.is_some_and(|c|c.part_number.is_some()),switched_off:component.is_some_and(|c|c.switched_off)}
    }).map_err(|_|ListingError::PlacementLimit)?;
    let mut kids=vec![Vec::new();entries.len()];for(i,e)in entries.iter().enumerate(){if let Some(v)=e.kit.and_then(|k|kids.get_mut(k)){v.push(i)}}
    let ctx0=Context{components,entries,kids,kits:Vec::new()};
    let kits=grouping::kits(&ctx0.entries,&ctx0.kids,|e|(ctx0.part(e.component,Group::PartNumber),e.kind));
    let ctx=Context{kits,..ctx0};
    let top:Vec<usize>=ctx.entries.iter().enumerate().filter_map(|(i,e)|e.kit.is_none().then_some(i)).collect();
    let under=if request.view==ListingView::AllLevels{request.group}else{Group::PartNumber};
    Ok(ctx.level(&mut paths,&top,request.group,under,1))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn structured_and_flat_lists_count_repeated_subassembly_parts() {
        let mut components=BTreeMap::new();
        components.insert(1,Component{id:1,name:"Frame".into(),part_number:Some("A".into()),..Component::default()});
        components.insert(2,Component{id:2,name:"Bolt".into(),part_number:Some("B".into()),has_bodies:true,..Component::default()});
        let occurrences=vec![Occurrence{id:1,parent:0,component:1,kind:ListingType::Normal},Occurrence{id:2,parent:0,component:1,kind:ListingType::Normal},Occurrence{id:3,parent:1,component:2,kind:ListingType::Normal},Occurrence{id:4,parent:1,component:2,kind:ListingType::Normal}];
        let request=Request{source:0,view:ListingView::AllLevels,group:Group::PartNumber,fold:false,purchased_contents:false,suppressed_parts:false,members:true,max_depth:50,max_placements:100};
        let rows=list(&components,&occurrences,request).unwrap();
        assert_eq!(rows.len(),1);assert_eq!(rows[0].part_number,"A");assert_eq!(rows[0].count,2);
        assert_eq!(rows[0].children.len(),1);assert_eq!(rows[0].children[0].part_number,"B");assert_eq!(rows[0].children[0].count,4);assert_eq!(rows[0].children[0].each,2);
        assert_eq!(rows[0].children[0].paths,vec![vec![1,3],vec![1,4],vec![2,3],vec![2,4]]);
        let flat=list(&components,&occurrences,Request{view:ListingView::PartsOnly,..request}).unwrap();
        assert_eq!(flat.len(),1);assert_eq!(flat[0].part_number,"B");assert_eq!(flat[0].count,4);
    }
    #[test]
    fn root_only_body_becomes_single_design_row() {
        let mut components=BTreeMap::new();
        components.insert(0,Component { id:0, name:"plate".into(), part_number:Some("P1".into()), has_bodies:true, ..Component::default() });
        let req=Request {source:0,view:ListingView::PartsOnly,group:Group::PartNumber,fold:false,purchased_contents:false,suppressed_parts:false,members:true,max_depth:20,max_placements:100};
        let rows=list(&components,&[],req).unwrap();assert_eq!(rows.len(),1);assert_eq!(rows[0].names,["plate"]);assert_eq!(rows[0].part_number,"P1");assert_eq!(rows[0].quantity,Quantity::Count);
    }
    #[test]
    fn invalid_source_and_placement_limit_are_refused() {
        let components=BTreeMap::new();let request=Request{source:3,view:ListingView::PartsOnly,group:Group::PartNumber,fold:false,purchased_contents:false,suppressed_parts:false,members:false,max_depth:1,max_placements:0};
        assert_eq!(list(&components,&[],request).unwrap_err(),ListingError::UnknownSource);
        let occurrences=[Occurrence{id:1,parent:0,component:3,kind:ListingType::Normal}];
        assert_eq!(list(&components,&occurrences,Request{source:0,..request}).unwrap_err(),ListingError::PlacementLimit);
    }
}
