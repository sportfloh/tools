//! Random problems and the choice of topics for mixed practice.

use crate::progress::{Progress, TopicStats};
use crate::rules::Topic;
use crate::steps::{Step, rule_steps, units_tens_steps};

/// Difficulty levels per topic.
pub const LEVELS: usize = 4;

/// One multiplication to solve with a topic's method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Problem {
    pub topic: Topic,
    pub a: u32,
    pub b: u32,
}

impl Problem {
    /// The problem every lesson opens with.
    pub fn example(topic: Topic) -> Self {
        match topic {
            Topic::Times(rule) => Problem {
                topic,
                a: 413,
                b: rule.multiplier,
            },
            Topic::AnyByAny => Problem {
                topic,
                a: 43,
                b: 26,
            },
        }
    }

    pub fn random(rng: &mut Rng, topic: Topic, level: usize) -> Self {
        let (a_digits, b_digits) = level_digits(topic, level);
        let a = rng.number(a_digits);
        let b = match (topic, b_digits) {
            (Topic::Times(rule), _) => rule.multiplier,
            (Topic::AnyByAny, digits) => rng.number(digits.unwrap_or(2)),
        };
        Problem { topic, a, b }
    }

    pub fn steps(&self) -> Vec<Step> {
        match self.topic {
            Topic::Times(rule) => rule_steps(rule, self.a),
            Topic::AnyByAny => units_tens_steps(self.a, self.b),
        }
    }
}

/// How many digits both factors have at `level`. A rule's multiplier is fixed.
pub fn level_digits(topic: Topic, level: usize) -> (u32, Option<u32>) {
    let level = level.min(LEVELS - 1);
    match topic {
        Topic::Times(_) => (level as u32 + 2, None),
        Topic::AnyByAny => {
            let (a, b) = [(2, 2), (3, 2), (3, 3), (4, 3)][level];
            (a, Some(b))
        }
    }
}

/// A topic for mixed practice among those already practised, weak ones more
/// often. `None` if nothing has been practised yet.
pub fn pick_topic(rng: &mut Rng, progress: &Progress) -> Option<Topic> {
    let weighted: Vec<(Topic, u32)> = Topic::all()
        .filter_map(|topic| Some((topic, weight(progress.get(topic)?))))
        .collect();
    let total = weighted.iter().map(|(_, w)| w).sum::<u32>();
    if total == 0 {
        return None;
    }
    let mut left = rng.below(total);
    weighted.into_iter().find_map(|(topic, w)| {
        if left < w {
            return Some(topic);
        }
        left -= w;
        None
    })
}

/// 1 for a mastered topic without mistakes, up to 13 for one always wrong.
fn weight(stats: &TopicStats) -> u32 {
    let errors = 100 - stats.accuracy().unwrap_or(0);
    1 + errors / 10 + if stats.mastered() { 0 } else { 2 }
}

/// SplitMix64: tiny, and seedable for tests.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in `0..n`. The modulo bias is irrelevant for such small `n`.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n)) as u32
    }

    /// A number with exactly `digits` digits.
    fn number(&mut self, digits: u32) -> u32 {
        let low = 10u32.pow(digits - 1);
        low + self.below(9 * low)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RULES;

    fn len(n: u32) -> u32 {
        n.to_string().len() as u32
    }

    #[test]
    fn random_problems_have_the_level_s_digits() {
        let mut rng = Rng::new(1);
        for topic in Topic::all() {
            for level in 0..LEVELS {
                let (a, b) = level_digits(topic, level);
                for _ in 0..200 {
                    let p = Problem::random(&mut rng, topic, level);
                    assert_eq!(p.topic, topic);
                    assert_eq!(len(p.a), a);
                    match topic {
                        Topic::Times(rule) => assert_eq!(p.b, rule.multiplier),
                        Topic::AnyByAny => assert_eq!(Some(len(p.b)), b),
                    }
                }
            }
        }
    }

    #[test]
    fn random_problems_vary() {
        let mut rng = Rng::new(7);
        let first = Problem::random(&mut rng, Topic::AnyByAny, 3);
        assert!((0..20).any(|_| Problem::random(&mut rng, Topic::AnyByAny, 3) != first));
    }

    #[test]
    fn mixed_practice_needs_something_practised() {
        assert_eq!(pick_topic(&mut Rng::new(1), &Progress::default()), None);
    }

    #[test]
    fn mixed_practice_picks_practised_topics_and_favours_weak_ones() {
        let (strong, weak) = (Topic::Times(&RULES[0]), Topic::Times(&RULES[1]));
        let mut progress = Progress::default();
        for _ in 0..20 {
            progress.record(strong, true, 1_000);
            progress.record(weak, false, 1_000);
        }
        let mut rng = Rng::new(3);
        let picks: Vec<Topic> = (0..500)
            .filter_map(|_| pick_topic(&mut rng, &progress))
            .collect();
        let strong_picks = picks.iter().filter(|&&t| t == strong).count();
        let weak_picks = picks.iter().filter(|&&t| t == weak).count();
        assert_eq!(strong_picks + weak_picks, 500);
        assert!(strong_picks > 0);
        assert!(weak_picks > 3 * strong_picks);
    }
}
