use super::types::SidebarSection;

// Static sidebar entries (above the Tables section). Empty for now: the Finder-style placeholders
// are gone. Add an entry here when a real page exists, e.g.
// `SidebarSection { title: None, entries: vec![SidebarEntry { id: "x", icon: "🏠", label: "X", route: Route::… }] }`.
pub fn sidebar_registry() -> Vec<SidebarSection> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn entry_ids_are_unique() {
        let ids: Vec<_> = sidebar_registry().into_iter().flat_map(|s| s.entries).map(|e| e.id).collect();
        assert_eq!(ids.len(), ids.iter().collect::<HashSet<_>>().len());
    }
}
