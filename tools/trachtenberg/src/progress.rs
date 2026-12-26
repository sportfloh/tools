//! What is remembered about each topic (drill answers only).

use crate::rules::Topic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Answers that count for accuracy, average time and mastery.
pub const RECENT: usize = 20;
/// Accuracy (percent) over a full `RECENT` window that counts as mastered.
const MASTERED_PERCENT: u32 = 90;
/// Format of the stored JSON; anything else is ignored.
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Attempt {
    correct: bool,
    ms: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicStats {
    pub attempts: u32,
    pub correct: u32,
    pub streak: u32,
    pub best_streak: u32,
    /// The last `RECENT` answers, oldest first.
    recent: Vec<Attempt>,
}

impl TopicStats {
    fn record(&mut self, correct: bool, ms: u32) {
        self.attempts += 1;
        if correct {
            self.correct += 1;
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
        } else {
            self.streak = 0;
        }
        self.recent.push(Attempt { correct, ms });
        let excess = self.recent.len().saturating_sub(RECENT);
        self.recent.drain(..excess);
    }

    /// Percent of recent answers that were right, rounded.
    pub fn accuracy(&self) -> Option<u32> {
        let total = self.recent.len() as u32;
        let right = self.recent.iter().filter(|a| a.correct).count() as u32;
        (total > 0).then(|| (right * 100 + total / 2) / total)
    }

    /// Average time of the recent right answers.
    pub fn average_ms(&self) -> Option<u32> {
        average(self.recent.iter().filter(|a| a.correct).map(|a| a.ms))
    }

    pub fn mastered(&self) -> bool {
        self.recent.len() == RECENT && self.accuracy() >= Some(MASTERED_PERCENT)
    }
}

pub fn average(ms: impl Iterator<Item = u32>) -> Option<u32> {
    let (sum, count) = ms.fold((0u64, 0u64), |(s, n), ms| (s + u64::from(ms), n + 1));
    sum.checked_div(count).map(|avg| avg as u32)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    version: u32,
    /// By `Topic::key`.
    topics: BTreeMap<String, TopicStats>,
}

impl Default for Progress {
    fn default() -> Self {
        Progress {
            version: VERSION,
            topics: BTreeMap::new(),
        }
    }
}

impl Progress {
    /// Stored progress, or none if it is missing or unreadable.
    pub fn from_json(json: &str) -> Self {
        serde_json::from_str(json)
            .ok()
            .filter(|p: &Progress| p.version == VERSION)
            .unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn record(&mut self, topic: Topic, correct: bool, ms: u32) {
        self.topics
            .entry(topic.key())
            .or_default()
            .record(correct, ms);
    }

    /// `None` until the topic has been drilled.
    pub fn get(&self, topic: Topic) -> Option<&TopicStats> {
        self.topics.get(&topic.key())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(answers: &[(bool, u32)]) -> TopicStats {
        let mut s = TopicStats::default();
        for &(correct, ms) in answers {
            s.record(correct, ms);
        }
        s
    }

    #[test]
    fn counts_and_streaks() {
        let s = stats(&[(true, 1), (true, 1), (false, 1), (true, 1)]);
        assert_eq!((s.attempts, s.correct), (4, 3));
        assert_eq!((s.streak, s.best_streak), (1, 2));
    }

    #[test]
    fn accuracy_and_time_of_recent_answers() {
        assert_eq!(stats(&[]).accuracy(), None);
        assert_eq!(stats(&[(false, 9_000)]).average_ms(), None);
        let s = stats(&[(true, 2_000), (false, 9_000), (true, 4_000)]);
        assert_eq!(s.accuracy(), Some(67));
        assert_eq!(s.average_ms(), Some(3_000));
    }

    #[test]
    fn old_answers_drop_out_of_the_window() {
        let mut s = stats(&[(false, 1); RECENT]);
        for _ in 0..RECENT {
            s.record(true, 1);
        }
        assert_eq!(s.accuracy(), Some(100));
        assert_eq!(s.attempts, 2 * RECENT as u32);
    }

    #[test]
    fn mastered_needs_a_full_window_at_90_percent() {
        assert!(!stats(&[(true, 1); RECENT - 1]).mastered());
        let mut answers = [(true, 1); RECENT];
        answers[0].0 = false;
        answers[5].0 = false;
        assert!(stats(&answers).mastered()); // 18 of 20
        answers[6].0 = false;
        assert!(!stats(&answers).mastered());
    }

    #[test]
    fn json_round_trip() {
        let mut p = Progress::default();
        p.record(Topic::AnyByAny, true, 1_234);
        assert_eq!(Progress::from_json(&p.to_json()), p);
    }

    #[test]
    fn unreadable_json_starts_empty() {
        for json in ["", "nonsense", "{}", r#"{"version":99,"topics":{}}"#] {
            assert_eq!(Progress::from_json(json), Progress::default(), "{json}");
        }
    }
}
