//! Shared SolidCraft bill-of-material quantity accounting.
//! Geometry, expression evaluation and the complete assembly tree remain in their existing crates.
#![forbid(unsafe_code)]

pub mod walker;
pub mod grouping;
pub mod row;
pub mod listing;

/// What one placement of a component counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    Pieces(f64),
    /// Millimetres.
    Length(f64),
}

/// A row's quantity: what its placements add up to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Quantity {
    /// None of its definitions has a quantity: its count says it all.
    #[default]
    Count,
    Pieces(f64),
    /// Millimetres.
    Length(f64),
    Unknown(Uncounted),
}

/// Why a row's quantity isn't known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Uncounted {
    /// Pieces and lengths can't be added (a placement without a quantity is one piece).
    Mixed,
    /// A definition's quantity doesn't evaluate: a parameter it names is in error (or missing from
    /// a damaged file).
    Invalid,
}

/// What placements add up to, from each one's entry in the definitions' amounts: none without a
/// quantity (one piece), `Some(None)` when its quantity doesn't evaluate.
pub fn add_up<'a>(amounts: impl IntoIterator<Item = Option<&'a Option<Amount>>>) -> Quantity {
    let (mut pieces, mut length, mut typed) = (None, None, false);
    for amount in amounts {
        let (sum, n): (&mut Option<f64>, f64) = match amount {
            None => (&mut pieces, 1.0),
            Some(None) => return Quantity::Unknown(Uncounted::Invalid),
            Some(Some(Amount::Pieces(n))) => (&mut pieces, *n),
            Some(Some(Amount::Length(mm))) => (&mut length, *mm),
        };
        typed |= amount.is_some();
        *sum.get_or_insert(0.0) += n;
    }
    match (pieces, length) {
        _ if !typed => Quantity::Count,
        (Some(_), Some(_)) => Quantity::Unknown(Uncounted::Mixed),
        (None, Some(mm)) => Quantity::Length(mm),
        (n, None) => Quantity::Pieces(n.unwrap_or_default()),
    }
}

/// What the placements in one parent add up to, read as the row's `total` is: `parents` holds each
/// parent's amounts. A placement without a quantity is one piece beside ones that have them. Parents
/// that hold different amounts have no one quantity.
pub fn in_one<'a>(total: Quantity, parents: impl IntoIterator<Item = Vec<Option<&'a Option<Amount>>>>) -> Quantity {
    if matches!(total, Quantity::Count | Quantity::Unknown(_)) {
        return total;
    }
    // Amounts added up in another order differ in their last bits.
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
    let mut first = None;
    for amounts in parents {
        let count = amounts.len();
        let one = match (total, add_up(amounts)) {
            (Quantity::Pieces(_), Quantity::Count) => Quantity::Pieces(count as f64),
            (_, one) => one,
        };
        match (first, one) {
            (None, _) => first = Some(one),
            (Some(Quantity::Pieces(a)), Quantity::Pieces(b)) | (Some(Quantity::Length(a)), Quantity::Length(b)) if same(a, b) => {}
            _ => return Quantity::Unknown(Uncounted::Mixed),
        }
    }
    first.unwrap_or(total)
}


/// The parts-list view used by the original SolidCraft document BOM traversal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingView { PartsOnly, FirstLevel, AllLevels }
/// The type a placed component counts as in the assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListingType { Normal, Phantom, Reference, Purchased, Inseparable }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingWalk { Listed, PurchasedOnly }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListingHolds { All, Own, AllButPurchased }
#[derive(Clone, Copy, Debug, Default)]
pub struct ListingShape { pub contents: bool, pub bodies: bool, pub folded: bool, pub open_purchased: bool, pub off: bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListingStep { pub row: bool, pub inside: Option<ListingWalk>, pub kit: bool, pub holds: ListingHolds }

pub fn classify(view: ListingView, walk: ListingWalk, bom_type: ListingType, shape: ListingShape) -> ListingStep {
    let nothing = ListingStep { row: false, inside: None, kit: false, holds: ListingHolds::All };
    let row = |holds| ListingStep { row: true, holds, ..nothing };
    let contents = |walk| shape.contents.then_some(walk);
    match (bom_type, walk) {
        _ if shape.off => nothing,
        (ListingType::Reference, _) => nothing,
        (ListingType::Phantom, ListingWalk::Listed) => ListingStep { row: shape.bodies, inside: Some(ListingWalk::Listed), kit: false, holds: ListingHolds::Own },
        (ListingType::Phantom, ListingWalk::PurchasedOnly) => ListingStep { inside: Some(walk), ..nothing },
        (ListingType::Purchased, ListingWalk::Listed) if view == ListingView::AllLevels && shape.open_purchased => {
            ListingStep { inside: contents(ListingWalk::Listed), kit: true, ..row(ListingHolds::All) }
        }
        (ListingType::Purchased, _) => row(ListingHolds::All),
        (_, ListingWalk::PurchasedOnly) => ListingStep { inside: contents(ListingWalk::PurchasedOnly), ..nothing },
        (ListingType::Inseparable, ListingWalk::Listed) if shape.folded => ListingStep { inside: contents(ListingWalk::PurchasedOnly), kit: true, ..row(ListingHolds::All) },
        (ListingType::Inseparable, ListingWalk::Listed) => match view {
            ListingView::PartsOnly => ListingStep { inside: contents(ListingWalk::PurchasedOnly), ..row(ListingHolds::AllButPurchased) },
            ListingView::FirstLevel | ListingView::AllLevels => row(ListingHolds::All),
        },
        (ListingType::Normal, ListingWalk::Listed) if shape.folded => ListingStep { inside: contents(ListingWalk::Listed), kit: true, ..row(ListingHolds::All) },
        (ListingType::Normal, ListingWalk::Listed) => match view {
            ListingView::PartsOnly => ListingStep { row: !shape.contents || shape.bodies, inside: contents(ListingWalk::Listed), kit: false, holds: ListingHolds::Own },
            ListingView::FirstLevel => row(ListingHolds::All),
            ListingView::AllLevels => ListingStep { inside: contents(ListingWalk::Listed), kit: true, ..row(ListingHolds::All) },
        },
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_bom_classification_covers_assembly_views() {
        use ListingType::*; use ListingView::*; use ListingWalk::*;
        let shape=ListingShape { contents:true, ..ListingShape::default() };
        let normal=classify(PartsOnly,Listed,Normal,shape);
        assert!(!normal.row); assert_eq!(normal.inside,Some(Listed));
        let bought=classify(AllLevels,Listed,Purchased,ListingShape {open_purchased:true,..shape});
        assert!(bought.row && bought.kit); assert_eq!(bought.inside,Some(Listed));
        assert!(!classify(PartsOnly,Listed,Reference,shape).row);
        let phantom=classify(PartsOnly,Listed,Phantom,ListingShape {bodies:true,..shape});
        assert!(phantom.row); assert_eq!(phantom.holds,ListingHolds::Own);
        let inseparable=classify(PartsOnly,Listed,Inseparable,shape);
        assert!(inseparable.row); assert_eq!(inseparable.inside,Some(PurchasedOnly));
        assert!(!classify(PartsOnly,Listed,Normal,ListingShape {off:true,..shape}).row);
    }
    #[test]
    fn counts_and_sums_typed_pieces_and_length() {
        let pieces=Some(Amount::Pieces(2.5)); let length=Some(Amount::Length(25.0));
        assert_eq!(add_up([None,None]),Quantity::Count);
        assert_eq!(add_up([Some(&pieces),None]),Quantity::Pieces(3.5));
        assert_eq!(add_up([Some(&length),Some(&length)]),Quantity::Length(50.0));
        assert_eq!(add_up([Some(&pieces),Some(&length)]),Quantity::Unknown(Uncounted::Mixed));
        assert_eq!(add_up([Some(&None)]),Quantity::Unknown(Uncounted::Invalid));
    }
    #[test]
    fn per_parent_totals_require_consistency() {
        let two=Some(Amount::Pieces(2.0));
        assert_eq!(in_one(Quantity::Pieces(4.0),[vec![Some(&two)],vec![Some(&two)]]),Quantity::Pieces(2.0));
        assert_eq!(in_one(Quantity::Pieces(3.0),[vec![Some(&two)],vec![None]]),Quantity::Unknown(Uncounted::Mixed));
    }
}
