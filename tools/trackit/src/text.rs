//! Small wording helpers shared by the UI.

/// "1 event", "3 events".
pub(crate) fn count_noun(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

#[cfg(test)]
mod tests {
    use super::count_noun;

    #[test]
    fn count_noun_singular_and_plural() {
        assert_eq!(count_noun(0, "topic"), "0 topics");
        assert_eq!(count_noun(1, "topic"), "1 topic");
        assert_eq!(count_noun(3, "event"), "3 events");
    }
}
