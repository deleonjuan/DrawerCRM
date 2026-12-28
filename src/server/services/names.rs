/// A name not in `existing`: `name` itself, else "name 2", "name 3", … A trailing number continues
/// from itself ("Base 4" taken → "Base 5"). Port of Teable's `getUniqName`.
pub fn uniq_name(name: &str, existing: &[String]) -> String {
    if !existing.iter().any(|e| e == name) {
        return name.to_string();
    }
    let (stem, mut n) = match name.rsplit_once(' ') {
        Some((stem, num)) if !stem.is_empty() && num.parse::<u32>().is_ok() => (stem.to_string(), num.parse::<u32>().unwrap()),
        _ => (name.to_string(), 1),
    };
    loop {
        n += 1;
        let candidate = format!("{stem} {n}");
        if !existing.iter().any(|e| *e == candidate) {
            return candidate;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::uniq_name;

    #[test]
    fn makes_names_unique() {
        let taken = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(uniq_name("Space", &taken(&[])), "Space");
        assert_eq!(uniq_name("Space", &taken(&["Space"])), "Space 2");
        assert_eq!(uniq_name("Space", &taken(&["Space", "Space 2"])), "Space 3");
        assert_eq!(uniq_name("Base 4", &taken(&["Base 4"])), "Base 5");
        assert_eq!(uniq_name("2024", &taken(&["2024"])), "2024 2");
    }
}
