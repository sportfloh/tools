//! Mastodon's character count: graphemes, with every URL counted as a flat
//! 23 characters.

/// The post length limit of the default Mastodon instance.
pub const MASTODON_LIMIT: usize = 500;
/// What Mastodon counts for any URL, whatever its real length.
const URL_WEIGHT: i64 = 23;

/// Counts extended grapheme clusters (UAX #29), i.e. what a human perceives
/// as one "character" — unlike `.chars().count()`, a decomposed diacritic
/// (base + combining mark) or an emoji with a skin-tone/ZWJ modifier counts
/// as 1, not 2+.
pub fn grapheme_count(text: &str) -> usize {
    use unicode_segmentation::UnicodeSegmentation;
    text.graphemes(true).count()
}

/// Effective Mastodon character count: any `http://` or `https://` URL
/// (terminated by whitespace or end-of-string) counts as a flat 23
/// characters, mirroring Mastodon's own counting behavior, regardless of
/// its real length. Everything else is counted by grapheme cluster via
/// `grapheme_count`.
pub fn mastodon_char_count(text: &str) -> usize {
    let mut total = grapheme_count(text) as i64;
    let mut search_from = 0usize;

    while let Some(start) = find_url_start(&text[search_from..]).map(|p| p + search_from) {
        let rest = &text[start..];
        let url_byte_len = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let url = &rest[..url_byte_len];
        total += URL_WEIGHT - grapheme_count(url) as i64;
        search_from = start + url_byte_len;
    }

    total.max(0) as usize
}

/// Byte offset of the first `http://` or `https://` in `s`.
fn find_url_start(s: &str) -> Option<usize> {
    [s.find("http://"), s.find("https://")]
        .into_iter()
        .flatten()
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grapheme_count_treats_combining_diacritic_as_one() {
        assert_eq!(grapheme_count("a\u{0308}"), 1);
    }

    #[test]
    fn mastodon_char_count_plain_text_matches_naive_count() {
        let s = "Kommenden Samstag ist wieder Tech-Event, ohne Links heute.";
        assert_eq!(mastodon_char_count(s), 58);
    }

    #[test]
    fn mastodon_char_count_single_url_counts_as_23() {
        assert_eq!(mastodon_char_count("Hello https://example.com world"), 35);
    }

    #[test]
    fn mastodon_char_count_multiple_urls_each_counts_as_23() {
        assert_eq!(
            mastodon_char_count("See https://a.com and http://b.com"),
            55
        );
    }

    #[test]
    fn mastodon_char_count_url_at_start_of_text() {
        assert_eq!(mastodon_char_count("https://a.com is great"), 32);
    }

    #[test]
    fn mastodon_char_count_url_at_end_of_text_no_trailing_space() {
        assert_eq!(
            mastodon_char_count("Check this out: https://a.com/page"),
            39
        );
    }

    #[test]
    fn mastodon_char_count_url_glued_to_trailing_punctuation_included_in_span() {
        assert_eq!(mastodon_char_count("Link: https://a.com/x, see more"), 38);
    }

    #[test]
    fn mastodon_char_count_long_url_still_counts_as_23() {
        let s = format!("Anmeldung hier: https://{} vielen Dank", "a".repeat(50));
        assert_eq!(mastodon_char_count(&s), 51);
    }

    #[test]
    fn mastodon_char_count_no_url_returns_plain_chars_count() {
        let s = "Über Rust und Größe – ohne Link.";
        assert_eq!(mastodon_char_count(s), grapheme_count(s));
    }

    #[test]
    fn mastodon_char_count_combining_diacritic_counts_as_one_grapheme() {
        assert_eq!(mastodon_char_count("a\u{0308}bc"), 3);
    }

    #[test]
    fn mastodon_char_count_emoji_with_modifier_counts_as_one_grapheme() {
        assert_eq!(mastodon_char_count("\u{1F44D}\u{1F3FD} toll"), 6);
    }
}
