//! The numbers of a text, written with digits or with words of either language.

use std::ops::Range;

use lg_core::language::Language;
use lg_core::text::Word;

/// A number of a text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Number {
    /// Its words.
    pub words: Range<usize>,
    /// What it can mean. "1.200" is a thousand and two hundred, or a bit more than one.
    pub values: Vec<f64>,
    /// Whether it is only the word "one", which is also an article.
    pub is_article: bool,
}

impl Number {
    /// Whether both can be the same number.
    pub(crate) fn is(&self, value: f64) -> bool {
        self.values
            .iter()
            .any(|own| (own - value).abs() < own.abs().max(1.0) * 1e-9)
    }

    /// The year that it can be, when it has four digits.
    pub(crate) fn year(&self, words: &[Word]) -> Option<i16> {
        let [word] = &words[self.words.clone()] else {
            return None;
        };
        if word.plain.len() != 4 {
            return None;
        }
        let year: i16 = word.plain.parse().ok()?;
        (1940..2100).contains(&year).then_some(year)
    }
}

/// What a word does in a number.
#[derive(Clone, Copy)]
enum Role {
    /// It is added to a larger part before it, as "five" in "twenty-five".
    Part(f64),
    /// It multiplies the part before it, as "thousand".
    Times(f64),
}

/// Words of numbers that both languages do not confuse.
const WORDS: [(&str, Role); 102] = {
    use Role::{Part, Times};
    [
        ("one", Part(1.0)),
        ("two", Part(2.0)),
        ("three", Part(3.0)),
        ("four", Part(4.0)),
        ("five", Part(5.0)),
        ("six", Part(6.0)),
        ("seven", Part(7.0)),
        ("eight", Part(8.0)),
        ("nine", Part(9.0)),
        ("ten", Part(10.0)),
        ("eleven", Part(11.0)),
        ("twelve", Part(12.0)),
        ("thirteen", Part(13.0)),
        ("fourteen", Part(14.0)),
        ("fifteen", Part(15.0)),
        ("sixteen", Part(16.0)),
        ("seventeen", Part(17.0)),
        ("eighteen", Part(18.0)),
        ("nineteen", Part(19.0)),
        ("twenty", Part(20.0)),
        ("thirty", Part(30.0)),
        ("forty", Part(40.0)),
        ("fifty", Part(50.0)),
        ("sixty", Part(60.0)),
        ("seventy", Part(70.0)),
        ("eighty", Part(80.0)),
        ("ninety", Part(90.0)),
        ("dozen", Times(12.0)),
        ("dozens", Times(12.0)),
        ("hundred", Times(100.0)),
        ("hundreds", Times(100.0)),
        ("thousand", Times(1e3)),
        ("thousands", Times(1e3)),
        ("million", Times(1e6)),
        ("millions", Times(1e6)),
        ("un", Part(1.0)),
        ("uno", Part(1.0)),
        ("una", Part(1.0)),
        ("dos", Part(2.0)),
        ("tres", Part(3.0)),
        ("cuatro", Part(4.0)),
        ("cinco", Part(5.0)),
        ("seis", Part(6.0)),
        ("siete", Part(7.0)),
        ("ocho", Part(8.0)),
        ("nueve", Part(9.0)),
        ("diez", Part(10.0)),
        ("doce", Part(12.0)),
        ("trece", Part(13.0)),
        ("catorce", Part(14.0)),
        ("quince", Part(15.0)),
        ("dieciseis", Part(16.0)),
        ("diecisiete", Part(17.0)),
        ("dieciocho", Part(18.0)),
        ("diecinueve", Part(19.0)),
        ("veinte", Part(20.0)),
        ("veintiun", Part(21.0)),
        ("veintiuno", Part(21.0)),
        ("veintiuna", Part(21.0)),
        ("veintidos", Part(22.0)),
        ("veintitres", Part(23.0)),
        ("veinticuatro", Part(24.0)),
        ("veinticinco", Part(25.0)),
        ("veintiseis", Part(26.0)),
        ("veintisiete", Part(27.0)),
        ("veintiocho", Part(28.0)),
        ("veintinueve", Part(29.0)),
        ("treinta", Part(30.0)),
        ("cuarenta", Part(40.0)),
        ("cincuenta", Part(50.0)),
        ("sesenta", Part(60.0)),
        ("setenta", Part(70.0)),
        ("ochenta", Part(80.0)),
        ("noventa", Part(90.0)),
        ("cien", Part(100.0)),
        ("ciento", Part(100.0)),
        ("cientos", Times(100.0)),
        ("cientas", Times(100.0)),
        ("centenas", Times(100.0)),
        ("centenares", Times(100.0)),
        ("doscientos", Part(200.0)),
        ("doscientas", Part(200.0)),
        ("trescientos", Part(300.0)),
        ("trescientas", Part(300.0)),
        ("cuatrocientos", Part(400.0)),
        ("cuatrocientas", Part(400.0)),
        ("quinientos", Part(500.0)),
        ("quinientas", Part(500.0)),
        ("seiscientos", Part(600.0)),
        ("seiscientas", Part(600.0)),
        ("setecientos", Part(700.0)),
        ("setecientas", Part(700.0)),
        ("ochocientos", Part(800.0)),
        ("ochocientas", Part(800.0)),
        ("novecientos", Part(900.0)),
        ("novecientas", Part(900.0)),
        ("mil", Times(1e3)),
        ("miles", Times(1e3)),
        ("millon", Times(1e6)),
        ("millones", Times(1e6)),
        ("mdp", Times(1e6)),
        ("mdd", Times(1e6)),
    ]
};

fn role(word: &str, language: Language) -> Option<Role> {
    match (word, language) {
        // "Once" is a word of time in English and a number in Spanish.
        ("once", Language::Es) => return Some(Role::Part(11.0)),
        ("twice", _) => return Some(Role::Part(2.0)),
        ("docena" | "docenas", _) => return Some(Role::Times(12.0)),
        ("decena" | "decenas", _) => return Some(Role::Times(10.0)),
        // A distance in English.
        ("miles" | "mil", Language::En) => return None,
        _ => {}
    }
    WORDS
        .iter()
        .find(|(name, _)| *name == word)
        .map(|(_, role)| *role)
}

/// Whether a word is a number or a part of one, in any language.
pub(crate) fn is_number(word: &str) -> bool {
    let is_article = matches!(word, "one" | "un" | "una" | "uno");
    let has_role = |language: Language| role(word, language).is_some();
    !is_article && (word.starts_with(char::is_numeric) || Language::ALL.into_iter().any(has_role))
}

/// What digits can mean, with what multiplies them in the same word, as in "10k".
fn digits(word: &str) -> Option<Vec<f64>> {
    let end = word
        .find(|sign: char| !sign.is_ascii_digit() && !matches!(sign, '.' | ','))
        .unwrap_or(word.len());
    let (number, rest) = word.split_at(end);
    if number.is_empty() {
        return None;
    }
    let times = match rest {
        "" | "st" | "nd" | "rd" | "th" | "h" | "hr" | "hrs" | "min" | "kg" | "km" | "cm" | "mm"
        | "g" | "o" | "a" | "os" | "as" | "er" | "ro" | "ra" | "do" | "da" | "to" | "ta" => 1.0,
        "k" => 1e3,
        "m" | "mdp" | "mdd" => 1e6,
        "bn" => 1e9,
        _ => return None,
    };
    let groups: Vec<&str> = number.split(['.', ',']).collect();
    let whole: String = groups.concat();
    let mut values = Vec::new();
    let is_grouped = groups.len() > 1 && groups[1..].iter().all(|group| group.len() == 3);
    if groups.len() == 1 || is_grouped {
        values.extend(whole.parse::<f64>().ok());
    }
    if groups.len() == 2 {
        values.extend(format!("{}.{}", groups[0], groups[1]).parse::<f64>().ok());
    } else if groups.len() > 2 && !is_grouped {
        let (last, first) = groups.split_last()?;
        values.extend(format!("{}.{last}", first.concat()).parse::<f64>().ok());
    }
    values.iter_mut().for_each(|value| *value *= times);
    (!values.is_empty()).then_some(values)
}

/// Finds the numbers of a text.
pub(crate) fn numbers(words: &[Word], language: Language) -> Vec<Number> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let is_percent = index > 0
            && matches!(words[index - 1].plain.as_str(), "por")
            && words[index].plain == "ciento";
        if is_percent {
            index += 1;
            continue;
        }
        if let Some(number) = at(words, index, language) {
            index = number.words.end;
            found.push(number);
        } else {
            index += 1;
        }
    }
    found
}

fn at(words: &[Word], start: usize, language: Language) -> Option<Number> {
    if let Some(mut values) = digits(&words[start].plain) {
        let mut end = start + 1;
        while let Some(Role::Times(times)) = words.get(end).and_then(|w| role(&w.plain, language)) {
            values.iter_mut().for_each(|value| *value *= times);
            end += 1;
        }
        // "11 mil 500"
        if language == Language::Es
            && end > start + 1
            && words[end - 1].plain == "mil"
            && let Some(rest) = words
                .get(end)
                .and_then(|word| word.plain.parse::<u16>().ok())
            && rest < 1000
        {
            values
                .iter_mut()
                .for_each(|value| *value += f64::from(rest));
            end += 1;
        }
        return Some(Number {
            words: start..end,
            values,
            is_article: false,
        });
    }
    // The part under a thousand, and what is complete before it.
    let (mut part, mut done) = (0.0_f64, 0.0_f64);
    let mut last = f64::INFINITY;
    let mut end = start;
    let mut index = start;
    while let Some(word) = words.get(index) {
        if index > start && word.starts_sentence {
            break;
        }
        match role(&word.plain, language) {
            // Each part is smaller than the one before it: "ciento veinte", but not "two twenty".
            Some(Role::Part(value)) if value < last && (last >= 20.0 || end == start) => {
                part += value;
                last = value;
            }
            Some(Role::Times(times)) => {
                if times >= 1e3 {
                    done += part.max(if done == 0.0 { 1.0 } else { 0.0 }) * times;
                    part = 0.0;
                } else {
                    part = part.max(1.0) * times;
                }
                last = times;
            }
            // "treinta y cinco", "a hundred and five"
            None if matches!(word.plain.as_str(), "y" | "and") && end == index && index > start => {
                let next = words.get(index + 1).and_then(|w| role(&w.plain, language));
                let is_part = matches!(next, Some(Role::Part(value)) if value < last);
                let joins = last >= 100.0 || (word.plain == "y" && last >= 30.0);
                if !(is_part && joins) {
                    break;
                }
                index += 1;
                continue;
            }
            _ => break,
        }
        index += 1;
        end = index;
    }
    let is_article =
        end == start + 1 && matches!(words[start].plain.as_str(), "one" | "un" | "una" | "uno");
    (end > start).then(|| Number {
        words: start..end,
        values: vec![done + part],
        is_article,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lg_core::text::words;

    fn values(text: &str, language: Language) -> Vec<f64> {
        numbers(&words(text), language)
            .into_iter()
            .map(|number| number.values[0])
            .collect()
    }

    #[test]
    fn digits_and_words_give_the_same_number() {
        for (text, language, expected) in [
            ("ciento veinte clientes", Language::Es, vec![120.0]),
            (
                "treinta y cinco mil quinientos pesos",
                Language::Es,
                vec![35_500.0],
            ),
            ("dos millones", Language::Es, vec![2e6]),
            ("once tiendas", Language::Es, vec![11.0]),
            ("once a week", Language::En, vec![]),
            (
                "twenty-five stops and three trucks",
                Language::En,
                vec![25.0, 3.0],
            ),
            ("two hundred and five orders", Language::En, vec![205.0]),
            ("1.2 million miles", Language::En, vec![1.2e6]),
            ("1,200,000 miles", Language::En, vec![1.2e6]),
            (
                "10k users on the 2nd floor",
                Language::En,
                vec![10_000.0, 2.0],
            ),
            ("two twenty minute talks", Language::En, vec![2.0, 20.0]),
            ("tres y cinco", Language::Es, vec![3.0, 5.0]),
            ("the 5S method and a B2 level", Language::En, vec![]),
        ] {
            assert_eq!(values(text, language), expected, "{text}");
        }
        let thousand = &numbers(&words("1.200 cajas"), Language::Es)[0];
        assert!(thousand.is(1200.0) && thousand.is(1.2));
    }
}
