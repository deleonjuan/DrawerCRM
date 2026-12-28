/// Order value between two neighbours (Teable uses float orders so inserts never renumber).
// ponytail: repeated inserts at the same spot halve the gap each time, ~50 before f64 runs out;
// renumber the siblings when that ever matters.
pub fn between(prev: Option<f64>, next: Option<f64>) -> f64 {
    match (prev, next) {
        (None, None) => 1.0,
        (Some(p), None) => p + 1.0,
        (None, Some(n)) => n - 1.0,
        (Some(p), Some(n)) => (p + n) / 2.0,
    }
}

#[cfg(test)]
mod tests {
    use super::between;

    #[test]
    fn between_neighbours() {
        assert_eq!(between(None, None), 1.0);
        assert_eq!(between(Some(2.0), None), 3.0);
        assert_eq!(between(None, Some(2.0)), 1.0);
        assert_eq!(between(Some(1.0), Some(2.0)), 1.5);
    }
}
