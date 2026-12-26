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
        match self {
            Term::Digit {
                digit,
                complement_from,
                double,
            } => {
                let base = complement_from.map_or(digit, |from| from - digit);
                i32::from(base) * if double { 2 } else { 1 }
            }
            Term::Neighbor(d) => i32::from(d),
            Term::HalfNeighbor(d) => i32::from(d / 2),
            Term::OddFive => 5,
            Term::LeadingMinus(m) => -i32::from(m),
            Term::Units(a, b) => i32::from(a * b % 10),
            Term::Tens(a, b) => i32::from(a * b / 10),
            Term::Carry(c) => c as i32,
        }
    }
}

impl Term {
    /// How the value comes about, if it is more than copying a digit.
    pub fn expression(self) -> Option<String> {
        match self {
            Term::Digit {
                digit,
                complement_from,
                double,
            } => match (complement_from, double) {
                (None, false) => None,
                (None, true) => Some(format!("{digit} × 2")),
                (Some(from), false) => Some(format!("{from} − {digit}")),
                (Some(from), true) => Some(format!("({from} − {digit}) × 2")),
            },
            Term::HalfNeighbor(d) => Some(format!("{d} ÷ 2")),
            Term::Units(a, b) | Term::Tens(a, b) => Some(format!("{a} × {b} = {}", a * b)),
            Term::Neighbor(_) | Term::OddFive | Term::LeadingMinus(_) | Term::Carry(_) => None,
        }
    }
}

impl Step {
    /// Add the carry coming in to `terms` and work out what to write.
    fn new(
        mut terms: Vec<Term>,
        carry_in: u32,
        marks_a: Vec<(usize, Mark)>,
        marks_b: Vec<(usize, Mark)>,
    ) -> Self {
        if carry_in > 0 {
            terms.push(Term::Carry(carry_in));
        }
        // Never negative: a rule's leading_minus is always covered by the
        // neighbor and the carry (every_rule_equals_real_multiplication).
        let total = terms.iter().map(|t| t.value()).sum::<i32>() as u32;
        Step {
            terms,
            total,
            write: (total % 10) as u8,
            carry: total / 10,
            marks_a,
            marks_b,
        }
    }
}

/// The decimal digits of `n`, rightmost first.
pub fn digits(mut n: u32) -> Vec<u8> {
    let mut out = vec![(n % 10) as u8];
    while n >= 10 {
        n /= 10;
        out.push((n % 10) as u8);
    }
    out
}

/// `n` × the rule's multiplier. One step per digit, one for the leading 0, and
/// one more to write a final carry if the leading total has two digits.
pub fn rule_steps(rule: &Rule, n: u32) -> Vec<Step> {
    let ds = digits(n);
    let mut steps = Vec::with_capacity(ds.len() + 2);
    let mut carry = 0;
    for place in 0..=ds.len() {
        let mut terms = Vec::new();
        let mut marks = vec![(place, Mark::Current)];
        // `None` at the leading 0.
        let digit = ds.get(place).copied();
        if let Some(digit) = digit.filter(|_| rule.uses_digit) {
            terms.push(Term::Digit {
                digit,
                complement_from: rule.complement.then_some(if place == 0 { 10 } else { 9 }),
                double: rule.double,
            });
        }
        if place > 0 && rule.neighbor != Neighbor::None {
            let neighbor = ds[place - 1];
            terms.push(match rule.neighbor {
                Neighbor::Half => Term::HalfNeighbor(neighbor),
                _ => Term::Neighbor(neighbor),
            });
            marks.push((place - 1, Mark::Neighbor));
        }
        if rule.five_if_odd && digit.is_some_and(|d| d % 2 == 1) {
            terms.push(Term::OddFive);
        }
        if digit.is_none() && rule.leading_minus > 0 {
            terms.push(Term::LeadingMinus(rule.leading_minus));
        }
        let step = Step::new(terms, carry, marks, Vec::new());
        carry = step.carry;
        steps.push(step);
    }
    if carry > 0 {
        steps.push(Step::new(Vec::new(), carry, Vec::new(), Vec::new()));
    }
    steps
}

/// `a × b` by units and tens: always digits(a) + digits(b) steps.
///
/// Every digit of `b` meets two digits of `a`: the units of its product with
/// one, and the tens of its product with that one's neighbor.
pub fn units_tens_steps(a: u32, b: u32) -> Vec<Step> {
    let (a, b) = (digits(a), digits(b));
    let mut steps = Vec::with_capacity(a.len() + b.len());
    let mut carry = 0;
    for place in 0..a.len() + b.len() {
        let mut terms = Vec::new();
        let (mut marks_a, mut marks_b) = (Vec::new(), Vec::new());
        let mut mark = |ia: usize, ib: usize| {
            for (marks, i) in [(&mut marks_a, ia), (&mut marks_b, ib)] {
                if !marks.contains(&(i, Mark::Current)) {
                    marks.push((i, Mark::Current));
                }
            }
        };
        for (ib, &db) in b.iter().enumerate().take(place + 1) {
            let ia = place - ib;
            if let Some(&da) = a.get(ia) {
                terms.push(Term::Units(da, db));
                mark(ia, ib);
            }
            if let Some(&da) = ia.checked_sub(1).and_then(|i| a.get(i)) {
                terms.push(Term::Tens(da, db));
                mark(ia - 1, ib);
            }
        }
        let step = Step::new(terms, carry, marks_a, marks_b);
        carry = step.carry;
        steps.push(step);
    }
    steps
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
    fn expressions_show_where_a_value_comes_from() {
        let digit = |complement_from, double| Term::Digit {
            digit: 1,
            complement_from,
            double,
        };
        assert_eq!(digit(None, false).expression(), None);
        assert_eq!(digit(Some(9), true).expression().unwrap(), "(9 − 1) × 2");
        assert_eq!(digit(Some(10), false).expression().unwrap(), "10 − 1");
        assert_eq!(Term::HalfNeighbor(3).expression().unwrap(), "3 ÷ 2");
        assert_eq!(Term::Tens(4, 6).expression().unwrap(), "4 × 6 = 24");
        assert_eq!(Term::Carry(1).expression(), None);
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
