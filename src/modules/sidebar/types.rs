use crate::routes::Route;

#[derive(Clone, PartialEq)]
pub struct SidebarEntry {
    pub id: &'static str,
    pub icon: &'static str,
    pub label: &'static str,
    pub route: Route,
}

#[derive(Clone, PartialEq)]
pub struct SidebarSection {
    pub title: Option<&'static str>,
    pub entries: Vec<SidebarEntry>,
}
