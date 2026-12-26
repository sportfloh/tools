//! The answer being typed, right to left.

use crate::steps::Step;

/// Digits typed so far, rightmost first (the order the method produces them).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry(Vec<u8>);

impl Entry {
    pub fn digits(&self) -> &[u8] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Write a digit to the left of the others, unless all `max` places are full.
    pub fn push(&mut self, _digit: u8, _max: usize) {
        todo!()
    }

    pub fn pop(&mut self) {
        self.0.pop();
    }

    /// The first step (from the right) whose digit is wrong or missing, `None`
    /// if the answer is right. Zeros in front of the number are optional.
    pub fn first_wrong_step(&self, _steps: &[Step]) -> Option<usize> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RULES;
    use crate::steps::rule_steps;

    fn entry(typed: &[u8]) -> Entry {
        let mut e = Entry::default();
        for &d in typed {
            e.push(d, 9);
        }
        e
    }

    /// 123 × 3 = 0369, written as 9, 6, 3, 0.
    fn steps() -> Vec<Step> {
        let rule = RULES.iter().find(|r| r.multiplier == 3).unwrap();
        rule_steps(rule, 123)
    }

    #[test]
    fn push_stops_at_the_last_place() {
        let mut e = Entry::default();
        for d in 1..=4 {
            e.push(d, 3);
        }
        assert_eq!(e.digits(), [1, 2, 3]);
    }

    #[test]
    fn right_answer_with_or_without_leading_zero() {
        assert_eq!(entry(&[9, 6, 3]).first_wrong_step(&steps()), None);
        assert_eq!(entry(&[9, 6, 3, 0]).first_wrong_step(&steps()), None);
    }

    #[test]
    fn first_wrong_step_is_counted_from_the_right() {
        assert_eq!(entry(&[9, 5, 2]).first_wrong_step(&steps()), Some(1));
        assert_eq!(entry(&[9, 6, 3, 1]).first_wrong_step(&steps()), Some(3));
    }

    #[test]
    fn missing_digits_are_wrong() {
        assert_eq!(entry(&[9, 6]).first_wrong_step(&steps()), Some(2));
        assert_eq!(entry(&[]).first_wrong_step(&steps()), Some(0));
    }

    #[test]
    fn superfluous_digits_are_wrong() {
        assert_eq!(entry(&[9, 6, 3, 0, 1]).first_wrong_step(&steps()), Some(4));
    }
}
