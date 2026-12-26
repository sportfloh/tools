//! The ten single-pass rules as data, and the topics a user can practise.

/// What the neighbor (the digit to the right) contributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Neighbor {
    None,
    /// Half of it, rounded down.
    Half,
    Full,
}

/// How to multiply by one small number, a digit at a time from the right.
///
/// Per digit: take it (or its complement: 10 − d for the last digit, 9 − d for
/// the others), double it if asked, add the neighbor's share, 5 if the digit is
/// odd, and the carry. For the 0 written in front of the number only the
/// neighbor's share (minus `leading_minus`) and the carry count.
#[derive(Debug, PartialEq, Eq)]
pub struct Rule {
    pub multiplier: u32,
    pub complement: bool,
    pub double: bool,
    /// ×5 ignores the digit itself, apart from "is it odd?".
    pub uses_digit: bool,
    pub neighbor: Neighbor,
    pub five_if_odd: bool,
    pub leading_minus: u8,
}

/// No digit, no neighbor: the base each rule below differs from.
const BASE: Rule = Rule {
    multiplier: 0,
    complement: false,
    double: false,
    uses_digit: true,
    neighbor: Neighbor::None,
    five_if_odd: false,
    leading_minus: 0,
};

/// In learning order: plain additions first, complements late.
pub static RULES: [Rule; 10] = [
    Rule {
        multiplier: 11,
        neighbor: Neighbor::Full,
        ..BASE
    },
    Rule {
        multiplier: 12,
        double: true,
        neighbor: Neighbor::Full,
        ..BASE
    },
    Rule {
        multiplier: 6,
        neighbor: Neighbor::Half,
        five_if_odd: true,
        ..BASE
    },
    Rule {
        multiplier: 7,
        double: true,
        neighbor: Neighbor::Half,
        five_if_odd: true,
        ..BASE
    },
    Rule {
        multiplier: 5,
        uses_digit: false,
        neighbor: Neighbor::Half,
        five_if_odd: true,
        ..BASE
    },
    Rule {
        multiplier: 9,
        complement: true,
        neighbor: Neighbor::Full,
        leading_minus: 1,
        ..BASE
    },
    Rule {
        multiplier: 8,
        complement: true,
        double: true,
        neighbor: Neighbor::Full,
        leading_minus: 2,
        ..BASE
    },
    Rule {
        multiplier: 4,
        complement: true,
        neighbor: Neighbor::Half,
        five_if_odd: true,
        leading_minus: 1,
        ..BASE
    },
    Rule {
        multiplier: 3,
        complement: true,
        double: true,
        neighbor: Neighbor::Half,
        five_if_odd: true,
        leading_minus: 2,
        ..BASE
    },
    Rule {
        multiplier: 2,
        double: true,
        ..BASE
    },
];

/// One thing to learn: a rule, or the general units-and-tens method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Times(&'static Rule),
    AnyByAny,
}

impl Topic {
    /// Every topic in learning order.
    pub fn all() -> impl Iterator<Item = Topic> {
        RULES.iter().map(Topic::Times).chain([Topic::AnyByAny])
    }

    /// Stable key for stored progress.
    pub fn key(self) -> String {
        match self {
            Topic::Times(rule) => format!("x{}", rule.multiplier),
            Topic::AnyByAny => "any".to_string(),
        }
    }
}
