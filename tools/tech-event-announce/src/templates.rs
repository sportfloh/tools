//! The four announcement texts (chat, e-mail subject and body, Mastodon)
//! and the settings they use. Pure Rust.

/// Start time used when the settings field is empty.
pub const DEFAULT_TIME: &str = "14 Uhr";
/// E-mail signature used when the settings field is empty.
pub const DEFAULT_SIGNATURE: &str = "sportfloh";

/// User-adjustable parts of the announcement texts.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Start time as written in the text, e.g. "14 Uhr".
    pub time: String,
    /// Name under the e-mail.
    pub signature: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            time: DEFAULT_TIME.into(),
            signature: DEFAULT_SIGNATURE.into(),
        }
    }
}

impl Settings {
    /// Settings from the two input fields as typed: trimmed, and an empty
    /// field falls back to its default.
    pub fn from_inputs(time: &str, signature: &str) -> Self {
        let or = |v: &str, default: &str| {
            let v = v.trim();
            if v.is_empty() { default } else { v }.to_string()
        };
        Settings {
            time: or(time, DEFAULT_TIME),
            signature: or(signature, DEFAULT_SIGNATURE),
        }
    }
}

pub fn chat(date: &str, topic: &str, description: &str, s: &Settings) -> String {
    format!(
        "Kommenden Samstag ({date}) ist wieder Tech-Event, zum Thema: {topic}\n\n\
         {description}\n\n\
         Wir starten wie immer um {time}; Eintritt ist wie immer kostenlos und ohne Anmeldung möglich.\n\
         Diese Info dürft Ihr gerne weiterleiten.",
        time = s.time
    )
}

pub fn email_subject(date: &str, topic: &str, s: &Settings) -> String {
    format!("Tech-Event - {topic} - Samstag {date} - {}", s.time)
}

/// The chat text with a greeting and the signature around it.
pub fn email_body(date: &str, topic: &str, description: &str, s: &Settings) -> String {
    format!(
        "Hallo Zusammen,\n\n{}\n\nGruß,\n{}",
        chat(date, topic, description, s),
        s.signature
    )
}

pub fn mastodon(date: &str, topic: &str, description: &str, s: &Settings) -> String {
    format!(
        "Kommenden Samstag ({date} ab {time}) ist wieder Tech-Event, zum Thema: {topic}\n\n\
         {description}",
        time = s.time
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_from_inputs_trims_and_falls_back_to_defaults() {
        assert_eq!(Settings::from_inputs("  ", ""), Settings::default());
        assert_eq!(
            Settings::from_inputs(" 15 Uhr ", "Orga"),
            Settings {
                time: "15 Uhr".into(),
                signature: "Orga".into()
            }
        );
    }

    fn custom() -> Settings {
        Settings {
            time: "15:30 Uhr".into(),
            signature: "Das Orga-Team".into(),
        }
    }

    #[test]
    fn subject_uses_custom_time() {
        assert_eq!(
            email_subject("08.11.2025", "Rust", &custom()),
            "Tech-Event - Rust - Samstag 08.11.2025 - 15:30 Uhr"
        );
    }

    #[test]
    fn email_body_uses_custom_signature_and_time() {
        let r = email_body("08.11.2025", "Rust", "Text.", &custom());
        assert!(r.ends_with("Gruß,\nDas Orga-Team"), "got: {r}");
        assert!(r.contains("um 15:30 Uhr;"));
        assert!(!r.contains("14 Uhr") && !r.contains("sportfloh"));
    }

    #[test]
    fn chat_and_mastodon_use_custom_time() {
        assert!(chat("08.11.2025", "Rust", "Text.", &custom()).contains("um 15:30 Uhr;"));
        assert!(mastodon("08.11.2025", "Rust", "Text.", &custom()).contains("ab 15:30 Uhr)"));
    }

    #[test]
    fn chat_renders_full_template() {
        let r = chat(
            "08.11.2025",
            "Rust im Alltag",
            "Ein Vortrag über Rust.",
            &Settings::default(),
        );
        assert!(r.contains("Samstag (08.11.2025)"), "missing date in parens");
        assert!(r.contains("zum Thema: Rust im Alltag"), "missing topic");
        assert!(
            r.contains("Ein Vortrag über Rust.\n\nWir"),
            "description must be followed by blank line"
        );
        assert!(r.contains("14 Uhr"), "missing time");
        assert!(r.contains("kostenlos"), "missing free-entry line");
        assert!(r.contains("weiterleiten"), "missing forward-info line");
    }

    #[test]
    fn chat_with_empty_inputs_preserves_structure() {
        let r = chat("", "", "", &Settings::default());
        assert!(
            r.contains("Samstag ()"),
            "date slot should be empty inside parens"
        );
        assert!(r.contains("zum Thema: "), "topic slot should be empty");
        assert!(r.contains("14 Uhr"));
    }

    #[test]
    fn email_subject_renders_correctly() {
        assert_eq!(
            email_subject("08.11.2025", "Rust im Alltag", &Settings::default()),
            "Tech-Event - Rust im Alltag - Samstag 08.11.2025 - 14 Uhr"
        );
    }

    #[test]
    fn email_subject_empty_inputs() {
        assert_eq!(
            email_subject("", "", &Settings::default()),
            "Tech-Event -  - Samstag  - 14 Uhr"
        );
    }

    #[test]
    fn email_body_renders_full_template() {
        let r = email_body(
            "08.11.2025",
            "Rust im Alltag",
            "Ein Vortrag über Rust.",
            &Settings::default(),
        );
        assert!(r.starts_with("Hallo Zusammen,"), "must start with greeting");
        assert!(r.contains("Samstag (08.11.2025)"));
        assert!(r.contains("zum Thema: Rust im Alltag"));
        assert!(
            r.contains("Ein Vortrag über Rust.\n\nWir"),
            "description must be followed by blank line"
        );
        assert!(r.contains("kostenlos"));
        assert!(r.contains("Gruß,"), "missing sign-off");
        assert!(r.contains("sportfloh"), "missing name");
    }

    #[test]
    fn mastodon_renders_correctly() {
        let r = mastodon(
            "08.11.2025",
            "Rust im Alltag",
            "Ein Vortrag.",
            &Settings::default(),
        );
        assert!(r.contains("08.11.2025 ab 14 Uhr"), "missing date+time");
        assert!(r.contains("zum Thema: Rust im Alltag"));
        assert!(r.contains("Ein Vortrag."));
    }
}
