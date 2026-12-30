//! Edits on a filter draft, addressed by a path of group indexes ([] = top group, [2] = the group
//! at index 2 of the top group). Pure functions so the filter editor stays simple and testable.
use crate::models::{Conjunction, FilterCondition, FilterGroup, FilterItem, FilterOperator};

pub fn group_mut<'a>(root: &'a mut FilterGroup, path: &[usize]) -> Option<&'a mut FilterGroup> {
    let mut group = root;
    for &i in path {
        match group.items.get_mut(i) {
            Some(FilterItem::Group(inner)) => group = inner,
            _ => return None,
        }
    }
    Some(group)
}

pub fn group_ref<'a>(root: &'a FilterGroup, path: &[usize]) -> Option<&'a FilterGroup> {
    let mut group = root;
    for &i in path {
        match group.items.get(i) {
            Some(FilterItem::Group(inner)) => group = inner,
            _ => return None,
        }
    }
    Some(group)
}

fn new_condition(field_id: &str) -> FilterItem {
    FilterItem::Condition(FilterCondition { field_id: field_id.into(), operator: FilterOperator::Is, value: None })
}

pub fn add_condition(root: &mut FilterGroup, path: &[usize], field_id: &str) {
    if let Some(g) = group_mut(root, path) {
        g.items.push(new_condition(field_id));
    }
}

/// A new group (holding one condition) at the end of the top group.
pub fn add_group(root: &mut FilterGroup, field_id: &str) {
    root.items.push(FilterItem::Group(FilterGroup { conjunction: Conjunction::And, items: vec![new_condition(field_id)] }));
}

/// Removes item `index` of the group at `path`; a nested group left empty goes too.
pub fn remove(root: &mut FilterGroup, path: &[usize], index: usize) {
    if let Some(g) = group_mut(root, path) {
        if index < g.items.len() {
            g.items.remove(index);
        }
    }
    if let Some((&last, parent)) = path.split_last() {
        let empty = group_mut(root, path).is_some_and(|g| g.items.is_empty());
        if empty {
            remove(root, parent, last);
        }
    }
}

pub fn set_conjunction(root: &mut FilterGroup, path: &[usize], conjunction: Conjunction) {
    if let Some(g) = group_mut(root, path) {
        g.conjunction = conjunction;
    }
}

pub fn condition_mut<'a>(root: &'a mut FilterGroup, path: &[usize], index: usize) -> Option<&'a mut FilterCondition> {
    match group_mut(root, path)?.items.get_mut(index)? {
        FilterItem::Condition(c) => Some(c),
        FilterItem::Group(_) => None,
    }
}

/// What to save: None once the top group is empty.
pub fn to_saved(root: &FilterGroup) -> Option<FilterGroup> {
    (!root.items.is_empty()).then(|| root.clone())
}

/// The view's filter plus "`field_id` has `choice_id`" (clicking a tag chip). With `only`, other
/// top-level conditions on that field go first. A top group that ORs its items is wrapped so the new
/// condition narrows the result instead of widening it. The same condition isn't added twice.
pub fn with_choice(filter: Option<&FilterGroup>, field_id: &str, operator: FilterOperator, choice_id: &str, only: bool) -> FilterGroup {
    let mut root = filter.cloned().unwrap_or_default();
    if root.conjunction == Conjunction::Or && !root.items.is_empty() {
        root = FilterGroup { conjunction: Conjunction::And, items: vec![FilterItem::Group(root)] };
    }
    if only {
        root.items.retain(|i| !matches!(i, FilterItem::Condition(c) if c.field_id == field_id));
    }
    let cond = FilterCondition { field_id: field_id.into(), operator, value: Some(choice_id.into()) };
    if !root.items.iter().any(|i| matches!(i, FilterItem::Condition(c) if *c == cond)) {
        root.items.push(FilterItem::Condition(cond));
    }
    root.conjunction = Conjunction::And;
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_by_a_choice() {
        let cond = |f: &str, v: &str| FilterItem::Condition(FilterCondition { field_id: f.into(), operator: FilterOperator::HasAnyOf, value: Some(v.into()) });
        let has = FilterOperator::HasAnyOf;
        // No filter yet.
        let g = with_choice(None, "tags", has, "vip", false);
        assert_eq!(g.items, [cond("tags", "vip")]);
        // Adds next to what's there; the same tag twice is one condition.
        let g = with_choice(Some(&g), "tags", has, "hot", false);
        let g = with_choice(Some(&g), "tags", has, "hot", false);
        assert_eq!(g.items, [cond("tags", "vip"), cond("tags", "hot")]);
        // "Only": the field's other conditions go, others stay.
        let mut g2 = g.clone();
        g2.items.push(cond("stage", "won"));
        let g2 = with_choice(Some(&g2), "tags", has, "vip", true);
        assert_eq!(g2.items, [cond("stage", "won"), cond("tags", "vip")]);
        // An OR group is kept whole and ANDed with the tag.
        let or = FilterGroup { conjunction: Conjunction::Or, items: vec![cond("a", "1"), cond("b", "2")] };
        let g3 = with_choice(Some(&or), "tags", has, "vip", false);
        assert_eq!(g3.conjunction, Conjunction::And);
        assert_eq!(g3.items, [FilterItem::Group(or), cond("tags", "vip")]);
    }

    #[test]
    fn edits_by_path() {
        let mut f = FilterGroup::default();
        add_condition(&mut f, &[], "fldA");
        add_group(&mut f, "fldB");
        add_condition(&mut f, &[1], "fldC");
        assert_eq!(f.condition_count(), 3);
        set_conjunction(&mut f, &[1], Conjunction::Or);
        assert_eq!(group_mut(&mut f, &[1]).unwrap().conjunction, Conjunction::Or);
        condition_mut(&mut f, &[1], 1).unwrap().value = Some("x".into());

        remove(&mut f, &[1], 0);
        assert_eq!(f.condition_count(), 2);
        remove(&mut f, &[1], 0); // last one in the group: the group goes too
        assert_eq!(f.items.len(), 1);
        remove(&mut f, &[], 0);
        assert_eq!(to_saved(&f), None);
        assert!(group_mut(&mut f, &[5]).is_none());
    }
}
