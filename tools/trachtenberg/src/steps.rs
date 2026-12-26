//! Works a multiplication out one answer digit at a time, keeping every term.
//! Lessons, guided practice and the feedback on mistakes all show these steps.

use crate::rules::{Neighbor, Rule};

/// One number added up in a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Term {
    /// The digit itself: `(from − digit) · 2`, each part only if the rule has it.
    Digit {
        digit: u8,
        complement_from: Option<u8>,
        double: bool,
    },
    Neighbor(u8),
    HalfNeighbor(u8),
    /// "+5 if odd", present only when the digit is odd.
    OddFive,
    /// What complement rules take off at the leading 0.
    LeadingMinus(u8),
    /// Units digit of `a · b` (general method).
    Units(u8, u8),
    /// Tens digit of `a · b` (general method).
    Tens(u8, u8),
    /// Present only when something was carried.
    Carry(u32),
}

/// Why a digit is highlighted in a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Current,
    Neighbor,
}

/// Everything needed to write one digit of the answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub terms: Vec<Term>,
    pub total: u32,
    pub write: u8,
    pub carry: u32,
    /// Digits of the first / second factor in use, by place (0 = rightmost).
    pub marks_a: Vec<(usize, Mark)>,
    pub marks_b: Vec<(usize, Mark)>,
}

impl Term {
    pub fn value(self) -> i32 {
        todo!()
    }
}

/// `n` × the rule's multiplier. One step per digit, one for the leading 0, and
/// one more to write a final carry if the leading total has two digits.
pub fn rule_steps(_rule: &Rule, _n: u32) -> Vec<Step> {
    todo!()
}

/// `a × b` by units and tens: always digits(a) + digits(b) steps.
pub fn units_tens_steps(_a: u32, _b: u32) -> Vec<Step> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::RULES;

    fn rule(multiplier: u32) -> &'static Rule {
        RULES.iter().find(|r| r.multiplier == multiplier).unwrap()
    }

    /// The number the written digits spell.
    fn answer(steps: &[Step]) -> u32 {
        steps
            .iter()
            .rev()
            .fold(0, |acc, s| acc * 10 + u32::from(s.write))
    }

    fn totals(steps: &[Step]) -> Vec<(u32, u8, u32)> {
        steps.iter().map(|s| (s.total, s.write, s.carry)).collect()
    }

    #[test]
    fn every_rule_equals_real_multiplication() {
        for rule in &RULES {
            for n in 1..10_000 {
                let steps = rule_steps(rule, n);
                assert_eq!(
                    answer(&steps),
                    n * rule.multiplier,
                    "{n} × {}",
                    rule.multiplier
                );
                assert_eq!(steps.last().unwrap().carry, 0);
                assert!(steps.iter().all(|s| s.carry <= 2));
            }
        }
    }

    #[test]
    fn units_tens_equals_real_multiplication() {
        for a in (10..10_000).step_by(37) {
            for b in (10..1_000).step_by(13) {
                let steps = units_tens_steps(a, b);
                assert_eq!(answer(&steps), a * b, "{a} × {b}");
                assert_eq!(steps.last().unwrap().carry, 0);
            }
        }
    }

    #[test]
    fn terms_add_up_to_the_total() {
        let by_rule = RULES.iter().flat_map(|r| rule_steps(r, 90_713));
        for step in by_rule.chain(units_tens_steps(9_087, 965)) {
            let sum: i32 = step.terms.iter().map(|t| t.value()).sum();
            assert_eq!(sum, step.total as i32);
        }
    }

    #[test]
    fn times_8_shows_the_worked_example() {
        let steps = rule_steps(rule(8), 413);
        assert_eq!(
            totals(&steps),
            [(14, 4, 1), (20, 0, 2), (13, 3, 1), (3, 3, 0)]
        );
        let digit = Term::Digit {
            digit: 1,
            complement_from: Some(9),
            double: true,
        };
        assert_eq!(steps[1].terms, [digit, Term::Neighbor(3), Term::Carry(1)]);
        assert_eq!(steps[1].marks_a, [(1, Mark::Current), (0, Mark::Neighbor)]);
        assert_eq!(
            steps[3].terms,
            [Term::Neighbor(4), Term::LeadingMinus(2), Term::Carry(1)]
        );
    }

    #[test]
    fn units_tens_shows_the_worked_example() {
        let steps = units_tens_steps(43, 26);
        assert_eq!(
            totals(&steps),
            [(8, 8, 0), (11, 1, 1), (11, 1, 1), (1, 1, 0)]
        );
        assert_eq!(
            steps[1].terms,
            [Term::Units(4, 6), Term::Tens(3, 6), Term::Units(3, 2)]
        );
        assert_eq!(steps[1].marks_a, [(1, Mark::Current), (0, Mark::Current)]);
        assert_eq!(steps[1].marks_b, [(0, Mark::Current), (1, Mark::Current)]);
    }

    #[test]
    fn leading_step_can_write_zero() {
        // 123 × 3 = 369: the leading 0 gives ½·1 − 2 + 2 = 0.
        let steps = rule_steps(rule(3), 123);
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[3].write, 0);
    }

    #[test]
    fn two_digit_leading_total_gets_its_own_carry_step() {
        // 99 × 12 = 1188: the leading 0 gives 9 + 2 = 11.
        let steps = rule_steps(rule(12), 99);
        assert_eq!(steps.len(), 4);
        assert_eq!((steps[2].total, steps[2].write, steps[2].carry), (11, 1, 1));
        assert_eq!(steps[3].terms, [Term::Carry(1)]);
    }

    #[test]
    fn odd_five_depends_on_the_digit_not_the_neighbor() {
        // 1005 × 7: only the 5 and the 1 are odd.
        let steps = rule_steps(rule(7), 1005);
        let fives: Vec<bool> = steps
            .iter()
            .map(|s| s.terms.contains(&Term::OddFive))
            .collect();
        assert_eq!(fives, [true, false, false, true, false]);
        assert_eq!(
            steps[1].terms,
            [
                Term::Digit {
                    digit: 0,
                    complement_from: None,
                    double: true
                },
                Term::HalfNeighbor(5),
                Term::Carry(1),
            ]
        );
    }
}
