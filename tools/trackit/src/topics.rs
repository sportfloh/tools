//! Rules for the topic list: name validation and display order.
//! Pure Rust, covered by native tests.

use crate::model::TopicHeader;
use std::cmp::Ordering;

/// Why a topic name was rejected.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NameError {
    Empty,
    Duplicate(String),
}

impl NameError {
    pub(crate) fn message(&self) -> String {
        match self {
            NameError::Empty => "A topic needs a name".into(),
            NameError::Duplicate(name) => format!("A topic named “{name}” already exists"),
        }
    }
}

/// Two topic names are the same topic if they match ignoring surrounding
/// whitespace and case ("running" = " Running ").
pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Trim `new` and check it against the names of all *other* topics
/// (see `same_name`). Returns the cleaned name.
pub(crate) fn validate_topic_name(new: &str, others: &[String]) -> Result<String, NameError> {
    let name = new.trim();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if others.iter().any(|o| same_name(o, name)) {
        return Err(NameError::Duplicate(name.to_string()));
    }
    Ok(name.to_string())
}

/// Names of all topics except the one with id `except` (pass "" for none).
pub(crate) fn other_names(headers: &[TopicHeader], except: &str) -> Vec<String> {
    headers
        .iter()
        .filter(|h| h.id != except)
        .map(|h| h.name.clone())
        .collect()
}

/// Index of the topic an import of `name` belongs to (see `same_name`).
pub(crate) fn index_of_name(headers: &[TopicHeader], name: &str) -> Option<usize> {
    headers.iter().position(|h| same_name(&h.name, name))
}

/// Display order: most entries (total) first, ties by name.
pub(crate) fn by_most_entries(a: &TopicHeader, b: &TopicHeader) -> Ordering {
    b.count_total
        .cmp(&a.count_total)
        .then_with(|| a.name.cmp(&b.name))
}

/// Sort topics into display order (see `by_most_entries`).
pub(crate) fn sort_topics(headers: &mut [TopicHeader]) {
    headers.sort_by(by_most_entries);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn header(id: &str, name: &str) -> TopicHeader {
        TopicHeader::new(id.into(), name.into())
    }

    #[test]
    fn validate_topic_name_trims() {
        assert_eq!(
            validate_topic_name("  Morning Run ", &names(&["Yoga"])),
            Ok("Morning Run".into())
        );
    }

    #[test]
    fn validate_topic_name_rejects_empty() {
        assert_eq!(validate_topic_name("   ", &[]), Err(NameError::Empty));
    }

    #[test]
    fn validate_topic_name_rejects_duplicate_ignoring_case() {
        assert_eq!(
            validate_topic_name("running", &names(&["Running", "Yoga"])),
            Err(NameError::Duplicate("running".into()))
        );
    }

    #[test]
    fn validate_topic_name_allows_own_name() {
        // The caller passes only the *other* topics, so keeping a name is fine.
        assert_eq!(
            validate_topic_name("Running", &names(&["Yoga"])),
            Ok("Running".into())
        );
    }

    #[test]
    fn other_names_skips_the_given_topic() {
        let list = [header("a", "Run"), header("b", "Yoga")];
        assert_eq!(other_names(&list, "a"), ["Yoga"]);
        assert_eq!(other_names(&list, ""), ["Run", "Yoga"]);
    }

    #[test]
    fn index_of_name_ignores_case_and_whitespace() {
        // An import of "running.txt" belongs to the existing "Running", just
        // as validate_topic_name would reject creating "running" next to it.
        let list = [header("a", "Yoga"), header("b", "Running")];
        assert_eq!(index_of_name(&list, "running"), Some(1));
        assert_eq!(index_of_name(&list, " YOGA "), Some(0));
        assert_eq!(index_of_name(&list, "Swim"), None);
    }

    #[test]
    fn sort_topics_by_total_then_name() {
        let h = |name: &str, count_total| TopicHeader {
            count_total,
            ..TopicHeader::new(name.into(), name.into())
        };
        let mut v = vec![h("Yoga", 2), h("Swim", 0), h("Run", 2), h("Bike", 10)];
        sort_topics(&mut v);
        let names: Vec<&str> = v.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["Bike", "Run", "Yoga", "Swim"]);
    }
}
