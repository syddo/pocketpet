//! Pure pet state and rules. No graphics, and never reads the system clock:
//! callers pass in `now`.

/// Placeholder marker until the pet rules land in M2.
pub fn is_placeholder() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::is_placeholder;

    #[test]
    fn smoke_test() {
        assert!(is_placeholder());
    }
}
