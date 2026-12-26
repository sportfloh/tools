//! Every text in English and German. `Texts` has one static per language, so a
//! missing translation does not compile.

use crate::rules::Topic;
use crate::steps::Term;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::De];

    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::De => "de",
        }
    }

    /// From a language tag such as "de-AT"; anything but German is English.
    pub fn from_tag(tag: &str) -> Lang {
        let primary = tag.split('-').next().unwrap_or_default();
        if primary.eq_ignore_ascii_case("de") {
            Lang::De
        } else {
            Lang::En
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::En => &EN,
            Lang::De => &DE,
        }
    }

    /// Seconds with one decimal, in the language's notation.
    pub fn seconds(self, ms: u32) -> String {
        let s = format!("{:.1} s", f64::from(ms) / 1000.0);
        match self {
            Lang::En => s,
            Lang::De => s.replace('.', ","),
        }
    }
}

/// How a topic is taught.
pub struct Lesson {
    /// The method in a few words, for the topic list.
    pub short: &'static str,
    pub intro: &'static str,
    /// Heading and rule for each part of the number.
    pub points: &'static [(&'static str, &'static str)],
}

pub struct Texts {
    pub back: &'static str,
    pub language: &'static str,
    pub any_by_any: &'static str,

    pub basics_title: &'static str,
    pub basics: &'static [&'static str],
    pub mastered: &'static str,
    pub not_practised: &'static str,
    pub best_streak: &'static str,
    pub mixed: &'static str,
    pub mixed_hint: &'static str,
    pub mixed_locked: &'static str,

    pub learn: &'static str,
    pub guided: &'static str,
    pub drill: &'static str,
    pub lesson: fn(Topic) -> Lesson,

    pub example: &'static str,
    pub new_example: &'static str,
    pub previous_step: &'static str,
    pub next_step: &'static str,

    pub term: fn(Term) -> &'static str,
    pub write: &'static str,
    pub carry: &'static str,
    pub no_carry: &'static str,

    pub guided_hint: &'static str,
    pub show_carry: &'static str,
    pub show_step: &'static str,
    pub try_again: &'static str,
    pub next_problem: &'static str,
    pub correct: &'static str,

    pub digits: &'static str,
    pub drill_hint: &'static str,
    pub start: &'static str,
    pub again: &'static str,
    pub problem: &'static str,
    pub wrong: &'static str,
    pub your_answer: &'static str,
    pub first_mistake: &'static str,
    pub result: &'static str,
    pub average_time: &'static str,

    pub keypad: &'static str,
    pub delete: &'static str,
}

static EN: Texts = Texts {
    back: "Back",
    language: "Language",
    any_by_any: "Any × any",

    basics_title: "How the method works",
    basics: &[
        "Work from right to left and write one digit of the answer at a time.",
        "Write a 0 in front of the number first. It gets a step of its own.",
        "The neighbor is the digit on the right. The last digit has none, so it counts as 0.",
        "Half always rounds down: half of 7 is 3.",
        "“+5 if odd” looks at the digit itself, never at the neighbor.",
        "If a step gives 10 or more, write the last digit and carry the rest.",
    ],
    mastered: "Mastered",
    not_practised: "Not practised yet",
    best_streak: "best streak",
    mixed: "Mixed practice",
    mixed_hint: "Topics you have drilled, weak ones more often.",
    mixed_locked: "Finish a drill problem in at least two topics to unlock this.",

    learn: "Learn",
    guided: "Guided",
    drill: "Drill",
    lesson: lesson_en,

    example: "Example",
    new_example: "New example",
    previous_step: "Previous",
    next_step: "Next",

    term: |term| match term {
        Term::Digit { .. } => "digit",
        Term::Neighbor(_) => "neighbor",
        Term::HalfNeighbor(_) => "half neighbor",
        Term::OddFive => "odd digit",
        Term::LeadingMinus(_) => "leading 0",
        Term::Units(..) => "units",
        Term::Tens(..) => "tens",
        Term::Carry(_) => "carry",
    },
    write: "write",
    carry: "carry",
    no_carry: "no carry",

    guided_hint: "Enter the next digit of the answer, from right to left.",
    show_carry: "Show the carry",
    show_step: "Show this step",
    try_again: "Not quite. This is the step:",
    next_problem: "Next problem",
    correct: "Correct",

    digits: "Digits",
    drill_hint: "10 problems against the clock. Type the answer from right to left.",
    start: "Start",
    again: "Again",
    problem: "Problem",
    wrong: "Wrong",
    your_answer: "Your answer",
    first_mistake: "first mistake",
    result: "Result",
    average_time: "Average time",

    keypad: "Keypad",
    delete: "Delete",
};

static DE: Texts = Texts {
    back: "Zurück",
    language: "Sprache",
    any_by_any: "Beliebig × beliebig",

    basics_title: "So funktioniert die Methode",
    basics: &[
        "Rechne von rechts nach links und schreibe eine Ziffer des Ergebnisses nach der anderen.",
        "Schreibe zuerst eine 0 vor die Zahl. Sie bekommt einen eigenen Schritt.",
        "Der Nachbar ist die Ziffer rechts daneben. Die letzte Ziffer hat keinen, er zählt dort als 0.",
        "Die Hälfte wird immer abgerundet: Die Hälfte von 7 ist 3.",
        "„+5 bei ungerade“ richtet sich nach der Ziffer selbst, nie nach dem Nachbarn.",
        "Ergibt ein Schritt 10 oder mehr, schreibe die letzte Ziffer und übertrage den Rest.",
    ],
    mastered: "Gemeistert",
    not_practised: "Noch nicht geübt",
    best_streak: "beste Serie",
    mixed: "Gemischte Übung",
    mixed_hint: "Themen, die du schon trainiert hast, schwache häufiger.",
    mixed_locked: "Löse in mindestens zwei Themen eine Trainingsaufgabe, um dies freizuschalten.",

    learn: "Lernen",
    guided: "Geführt",
    drill: "Training",
    lesson: lesson_de,

    example: "Beispiel",
    new_example: "Neues Beispiel",
    previous_step: "Zurück",
    next_step: "Weiter",

    term: |term| match term {
        Term::Digit { .. } => "Ziffer",
        Term::Neighbor(_) => "Nachbar",
        Term::HalfNeighbor(_) => "halber Nachbar",
        Term::OddFive => "ungerade",
        Term::LeadingMinus(_) => "führende 0",
        Term::Units(..) => "Einer",
        Term::Tens(..) => "Zehner",
        Term::Carry(_) => "Übertrag",
    },
    write: "schreibe",
    carry: "Übertrag",
    no_carry: "kein Übertrag",

    guided_hint: "Gib die nächste Ziffer des Ergebnisses ein, von rechts nach links.",
    show_carry: "Übertrag anzeigen",
    show_step: "Schritt zeigen",
    try_again: "Nicht ganz. So geht der Schritt:",
    next_problem: "Nächste Aufgabe",
    correct: "Richtig",

    digits: "Stellen",
    drill_hint: "10 Aufgaben auf Zeit. Tippe das Ergebnis von rechts nach links.",
    start: "Start",
    again: "Nochmal",
    problem: "Aufgabe",
    wrong: "Falsch",
    your_answer: "Deine Antwort",
    first_mistake: "erster Fehler",
    result: "Ergebnis",
    average_time: "Zeit im Schnitt",

    keypad: "Ziffernblock",
    delete: "Löschen",
};

fn lesson_en(topic: Topic) -> Lesson {
    const LAST: &str = "Last digit";
    const MIDDLE: &str = "Other digits";
    const LEADING: &str = "Leading 0";
    let Topic::Times(rule) = topic else {
        return Lesson {
            short: "units and tens of digit pairs",
            intro: "Works for any two numbers, without adding up long rows. Write as many zeros in front of the first number as the second one has digits.",
            points: &[
                (
                    "Pairs",
                    "Start with the last digits of both numbers. With every step, each digit of the second number moves one place to the left along the first number.",
                ),
                (
                    "Units",
                    "Multiply each pair and keep only the units: 4 × 6 = 24 gives 4.",
                ),
                (
                    "Tens",
                    "Multiply the neighbor of the pair's first digit as well, but keep only the tens: 3 × 6 = 18 gives 1.",
                ),
                (
                    "Sum",
                    "Add all of these and the carry. Write the last digit and carry the rest.",
                ),
            ],
        };
    };
    match rule.multiplier {
        2 => Lesson {
            short: "double the digit",
            intro: "Double each digit. The neighbor plays no part, so this is good practice for carrying.",
            points: &[
                ("Every digit", "Double it and add the carry."),
                (LEADING, "Write the carry."),
            ],
        },
        3 => Lesson {
            short: "9 − digit, doubled, + half neighbor",
            intro: "Like × 8, but with half the neighbor, and 5 more if the digit is odd.",
            points: &[
                (LAST, "Subtract it from 10 and double. Add 5 if it is odd."),
                (
                    MIDDLE,
                    "Subtract from 9, double, add half the neighbor. Add 5 if the digit is odd.",
                ),
                (LEADING, "Half the neighbor minus 2."),
            ],
        },
        4 => Lesson {
            short: "9 − digit + half neighbor",
            intro: "Like × 9, but with half the neighbor, and 5 more if the digit is odd.",
            points: &[
                (LAST, "Subtract it from 10. Add 5 if it is odd."),
                (
                    MIDDLE,
                    "Subtract from 9 and add half the neighbor. Add 5 if the digit is odd.",
                ),
                (LEADING, "Half the neighbor minus 1."),
            ],
        },
        5 => Lesson {
            short: "half neighbor",
            intro: "Use half the neighbor. The digit itself only decides whether 5 is added. There is never a carry.",
            points: &[
                (LAST, "Write 5 if it is odd, otherwise 0."),
                (MIDDLE, "Half the neighbor. Add 5 if the digit is odd."),
                (LEADING, "Half the neighbor."),
            ],
        },
        6 => Lesson {
            short: "digit + half neighbor",
            intro: "Add half the neighbor to each digit, and 5 more if the digit is odd.",
            points: &[
                (LAST, "Write it down. Add 5 if it is odd."),
                (
                    MIDDLE,
                    "Digit plus half the neighbor. Add 5 if the digit is odd.",
                ),
                (LEADING, "Half the neighbor."),
            ],
        },
        7 => Lesson {
            short: "double the digit + half neighbor",
            intro: "Like × 6, but double the digit first.",
            points: &[
                (LAST, "Double it. Add 5 if it is odd."),
                (
                    MIDDLE,
                    "Double the digit and add half the neighbor. Add 5 if the digit is odd.",
                ),
                (LEADING, "Half the neighbor."),
            ],
        },
        8 => Lesson {
            short: "9 − digit, doubled, + neighbor",
            intro: "Like × 9, but double the difference.",
            points: &[
                (LAST, "Subtract it from 10 and double."),
                (MIDDLE, "Subtract from 9, double, add the neighbor."),
                (LEADING, "The neighbor minus 2."),
            ],
        },
        9 => Lesson {
            short: "9 − digit + neighbor",
            intro: "Use what is missing to 9, or to 10 for the last digit, and add the neighbor.",
            points: &[
                (LAST, "Subtract it from 10."),
                (MIDDLE, "Subtract from 9 and add the neighbor."),
                (LEADING, "The neighbor minus 1."),
            ],
        },
        11 => Lesson {
            short: "digit + neighbor",
            intro: "Add the neighbor to each digit. This is the easiest rule and the base for the others.",
            points: &[
                (LAST, "Write it down: it has no neighbor."),
                (MIDDLE, "Digit plus neighbor."),
                (LEADING, "The neighbor."),
            ],
        },
        12 => Lesson {
            short: "double the digit + neighbor",
            intro: "Like × 11, but double the digit first.",
            points: &[
                (LAST, "Double it."),
                (MIDDLE, "Double the digit and add the neighbor."),
                (LEADING, "The neighbor."),
            ],
        },
        m => unreachable!("no lesson for × {m}"),
    }
}

fn lesson_de(topic: Topic) -> Lesson {
    const LAST: &str = "Letzte Ziffer";
    const MIDDLE: &str = "Andere Ziffern";
    const LEADING: &str = "Führende 0";
    let Topic::Times(rule) = topic else {
        return Lesson {
            short: "Einer und Zehner von Ziffernpaaren",
            intro: "Klappt für zwei beliebige Zahlen, ohne lange Reihen zu addieren. Schreibe so viele Nullen vor die erste Zahl, wie die zweite Stellen hat.",
            points: &[
                (
                    "Paare",
                    "Beginne mit den letzten Ziffern beider Zahlen. Mit jedem Schritt rückt jede Ziffer der zweiten Zahl an der ersten Zahl eine Stelle nach links.",
                ),
                (
                    "Einer",
                    "Multipliziere jedes Paar und behalte nur die Einer: 4 × 6 = 24 ergibt 4.",
                ),
                (
                    "Zehner",
                    "Multipliziere auch den Nachbarn der ersten Ziffer des Paares, behalte dort aber nur die Zehner: 3 × 6 = 18 ergibt 1.",
                ),
                (
                    "Summe",
                    "Addiere alles und den Übertrag. Schreibe die letzte Ziffer und übertrage den Rest.",
                ),
            ],
        };
    };
    match rule.multiplier {
        2 => Lesson {
            short: "Ziffer verdoppeln",
            intro: "Verdopple jede Ziffer. Der Nachbar spielt keine Rolle, also eine gute Übung für den Übertrag.",
            points: &[
                ("Jede Ziffer", "Verdopple sie und addiere den Übertrag."),
                (LEADING, "Schreibe den Übertrag."),
            ],
        },
        3 => Lesson {
            short: "9 − Ziffer, verdoppelt, + halber Nachbar",
            intro: "Wie × 8, aber mit dem halben Nachbarn und 5 mehr, wenn die Ziffer ungerade ist.",
            points: &[
                (
                    LAST,
                    "Zieh sie von 10 ab und verdopple. Addiere 5, wenn sie ungerade ist.",
                ),
                (
                    MIDDLE,
                    "Zieh sie von 9 ab, verdopple, addiere den halben Nachbarn. Addiere 5, wenn die Ziffer ungerade ist.",
                ),
                (LEADING, "Halber Nachbar minus 2."),
            ],
        },
        4 => Lesson {
            short: "9 − Ziffer + halber Nachbar",
            intro: "Wie × 9, aber mit dem halben Nachbarn und 5 mehr, wenn die Ziffer ungerade ist.",
            points: &[
                (
                    LAST,
                    "Zieh sie von 10 ab. Addiere 5, wenn sie ungerade ist.",
                ),
                (
                    MIDDLE,
                    "Zieh sie von 9 ab und addiere den halben Nachbarn. Addiere 5, wenn die Ziffer ungerade ist.",
                ),
                (LEADING, "Halber Nachbar minus 1."),
            ],
        },
        5 => Lesson {
            short: "halber Nachbar",
            intro: "Nimm den halben Nachbarn. Die Ziffer selbst entscheidet nur, ob 5 dazukommt. Einen Übertrag gibt es nie.",
            points: &[
                (LAST, "Schreibe 5, wenn sie ungerade ist, sonst 0."),
                (
                    MIDDLE,
                    "Halber Nachbar. Addiere 5, wenn die Ziffer ungerade ist.",
                ),
                (LEADING, "Halber Nachbar."),
            ],
        },
        6 => Lesson {
            short: "Ziffer + halber Nachbar",
            intro: "Addiere zu jeder Ziffer den halben Nachbarn und 5 mehr, wenn die Ziffer ungerade ist.",
            points: &[
                (LAST, "Schreibe sie hin. Addiere 5, wenn sie ungerade ist."),
                (
                    MIDDLE,
                    "Ziffer plus halber Nachbar. Addiere 5, wenn die Ziffer ungerade ist.",
                ),
                (LEADING, "Halber Nachbar."),
            ],
        },
        7 => Lesson {
            short: "Ziffer verdoppeln + halber Nachbar",
            intro: "Wie × 6, aber verdopple die Ziffer zuerst.",
            points: &[
                (LAST, "Verdopple sie. Addiere 5, wenn sie ungerade ist."),
                (
                    MIDDLE,
                    "Verdopple die Ziffer und addiere den halben Nachbarn. Addiere 5, wenn die Ziffer ungerade ist.",
                ),
                (LEADING, "Halber Nachbar."),
            ],
        },
        8 => Lesson {
            short: "9 − Ziffer, verdoppelt, + Nachbar",
            intro: "Wie × 9, aber verdopple die Differenz.",
            points: &[
                (LAST, "Zieh sie von 10 ab und verdopple."),
                (
                    MIDDLE,
                    "Zieh sie von 9 ab, verdopple, addiere den Nachbarn.",
                ),
                (LEADING, "Nachbar minus 2."),
            ],
        },
        9 => Lesson {
            short: "9 − Ziffer + Nachbar",
            intro: "Nimm, was bis 9 fehlt (bei der letzten Ziffer bis 10), und addiere den Nachbarn.",
            points: &[
                (LAST, "Zieh sie von 10 ab."),
                (MIDDLE, "Zieh sie von 9 ab und addiere den Nachbarn."),
                (LEADING, "Nachbar minus 1."),
            ],
        },
        11 => Lesson {
            short: "Ziffer + Nachbar",
            intro: "Addiere zu jeder Ziffer den Nachbarn. Das ist die einfachste Regel und die Grundlage der anderen.",
            points: &[
                (LAST, "Schreibe sie hin: Sie hat keinen Nachbarn."),
                (MIDDLE, "Ziffer plus Nachbar."),
                (LEADING, "Der Nachbar."),
            ],
        },
        12 => Lesson {
            short: "Ziffer verdoppeln + Nachbar",
            intro: "Wie × 11, aber verdopple die Ziffer zuerst.",
            points: &[
                (LAST, "Verdopple sie."),
                (MIDDLE, "Verdopple die Ziffer und addiere den Nachbarn."),
                (LEADING, "Der Nachbar."),
            ],
        },
        m => unreachable!("no lesson for × {m}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_has_a_lesson_in_every_language() {
        for lang in Lang::ALL {
            for topic in Topic::all() {
                let lesson = (lang.texts().lesson)(topic);
                assert!(!lesson.short.is_empty() && !lesson.intro.is_empty());
                assert!(lesson.points.len() >= 2, "{topic:?}");
            }
        }
    }

    #[test]
    fn lang_from_browser_tag() {
        assert_eq!(Lang::from_tag("de"), Lang::De);
        assert_eq!(Lang::from_tag("DE-at"), Lang::De);
        assert_eq!(Lang::from_tag("en-GB"), Lang::En);
        assert_eq!(Lang::from_tag("den"), Lang::En);
        assert_eq!(Lang::from_tag(""), Lang::En);
    }

    #[test]
    fn seconds_use_the_local_decimal_separator() {
        assert_eq!(Lang::En.seconds(4_230), "4.2 s");
        assert_eq!(Lang::De.seconds(4_230), "4,2 s");
    }
}
