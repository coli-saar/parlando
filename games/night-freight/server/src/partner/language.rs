//! Reading what the human said: the word-level helpers of the scripted partner.
//!
//! This unit owns the normal form of an utterance and the extraction of times,
//! engines and stations from it. The dialogue unit (`partner.rs`) relies on
//! these guarantees only:
//!
//! * [`normalize`] returns lower-case tokens separated by single spaces, with
//!   punctuation dropped (apostrophes vanish: "what's" becomes "whats"), number
//!   words turned into digits ("fourteen hundred" is "14 hundred", "E one" is
//!   "e 1") and clock times such as "14:00" kept whole.
//! * [`extract_time`] finds the first clock hour in a normalized text, in any
//!   spoken form, and returns the text with that time replaced by `#`.
//! * [`extract_engines`] and [`extract_stations`] find the engines and
//!   stations an utterance names, tolerating transcription slips.
//!
//! None of the functions fails: an utterance with nothing to find yields empty
//! results, and the dialogue unit asks the human to repeat.

/// The word before a clock hour that says how it is meant ("by 14:00", "after 7").
pub const PREPOSITIONS: [&str; 9] = ["at", "by", "before", "until", "till", "after", "from", "around", "past"];

/// A clock hour found in an utterance, with the word that introduced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeRef {
    /// The hour, 0 to 24.
    pub hour: u8,
    /// The preposition immediately before it ("by", "at", "after", ...), if any.
    pub prep: Option<String>,
    /// False when minutes other than ":00" were spoken, which the game cannot use.
    pub whole: bool,
}

/// Whether `word` is a number word from zero to nineteen; returns its value.
fn unit(word: &str) -> Option<u32> {
    const UNITS: [&str; 20] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
        "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    ];
    UNITS.iter().position(|u| *u == word).map(|i| i as u32)
}

/// Lower-cases, drops punctuation and turns number words into digits.
///
/// "Fourteen hundred" becomes "14 hundred", "E one" becomes "e 1", "twenty two"
/// becomes "22". A full stop or colon between digits survives as a colon, so
/// "14.00" and "14:00" stay whole.
pub fn normalize(text: &str) -> String {
    let lower = text.to_lowercase().replace("o'clock", "oclock").replace("o clock", "oclock").replace("a.m.", "am").replace("p.m.", "pm");
    let chars: Vec<char> = lower.chars().collect();
    let mut cleaned = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let digit_before = i > 0 && chars[i - 1].is_ascii_digit();
        let two_digits_after = chars.get(i + 1).is_some_and(|d| d.is_ascii_digit()) && chars.get(i + 2).is_some_and(|d| d.is_ascii_digit());
        if c == '.' && digit_before && two_digits_after {
            cleaned.push(':');
        } else if c.is_ascii_lowercase() || c.is_ascii_digit() || c == ':' || c == ' ' {
            cleaned.push(c);
        }
    }
    let tokens: Vec<&str> = cleaned.split_whitespace().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        if token == "twenty" {
            match tokens.get(i + 1).and_then(|t| unit(t)).filter(|n| (1..=4).contains(n)) {
                Some(n) => {
                    out.push((20 + n).to_string());
                    i += 2;
                    continue;
                }
                None => out.push("20".into()),
            }
        } else if let Some(n) = unit(token) {
            out.push(n.to_string());
        } else if token == "oh" {
            out.push("0".into());
        } else {
            out.push(token.to_string());
        }
        i += 1;
    }
    out.join(" ")
}

/// Whether the token is made only of 1 or 2 digits; returns the number.
fn small_number(token: &str) -> Option<u32> {
    (1..=2).contains(&token.len()).then(|| token.parse().ok()).flatten().filter(|_| token.bytes().all(|b| b.is_ascii_digit()))
}

/// Parses a token of the form `H:MM` or `HH:MM`.
fn clock_token(token: &str) -> Option<(u32, u32)> {
    let (h, m) = token.split_once(':')?;
    (m.len() == 2 && m.bytes().all(|b| b.is_ascii_digit())).then_some(())?;
    Some((small_number(h)?, m.parse().ok()?))
}

/// Splits a token such as `2pm` or `6oclock` into its number and its suffix.
fn number_with_suffix(token: &str) -> Option<(u32, &str)> {
    let digits = token.bytes().take_while(u8::is_ascii_digit).count();
    (1..=2).contains(&digits).then_some(())?;
    let suffix = &token[digits..];
    (!suffix.is_empty()).then(|| token[..digits].parse().ok().map(|n| (n, suffix))).flatten()
}

/// Finds the first clock hour in normalized `text` and returns it together with
/// the text in which the time (and a preposition right before it) is replaced by `#`.
///
/// The forms understood, tried in this order: `14:00`, `2 pm` / `2pm`,
/// `6 hundred` and `0 6 hundred` ("oh six hundred"), `6 oclock`, `1400`, `noon`,
/// `midnight` (hour 24 after "by", "before", "until" or "till", else 0) and a bare
/// hour after a preposition ("at 6", "after 7"), unless it counts something
/// ("2 hours", "3 cars").
pub fn extract_time(text: &str) -> (Option<TimeRef>, String) {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let prep_before = |i: usize| (i > 0 && PREPOSITIONS.contains(&tokens[i - 1])).then(|| tokens[i - 1].to_string());
    let finish = |from: usize, to: usize, hour: u32, whole: bool| {
        let start = if from > 0 && PREPOSITIONS.contains(&tokens[from - 1]) { from - 1 } else { from };
        let prep = prep_before(from);
        let mut rest: Vec<&str> = tokens[..start].to_vec();
        rest.push("#");
        rest.extend(&tokens[to..]);
        (Some(TimeRef { hour: hour.min(24) as u8, prep, whole }), rest.join(" "))
    };
    for (i, t) in tokens.iter().enumerate() {
        if let Some((h, m)) = clock_token(t) {
            return finish(i, i + 1, h, m == 0);
        }
    }
    for (i, t) in tokens.iter().enumerate() {
        let spaced = small_number(t).filter(|_| matches!(tokens.get(i + 1), Some(&"am") | Some(&"pm")));
        let attached = number_with_suffix(t).filter(|(_, s)| *s == "am" || *s == "pm");
        let (n, ampm, len) = match (spaced, attached) {
            (Some(n), _) => (n, tokens[i + 1], 2),
            (_, Some((n, s))) => (n, s, 1),
            _ => continue,
        };
        return finish(i, i + len, n % 12 + if ampm == "pm" { 12 } else { 0 }, true);
    }
    for i in 0..tokens.len() {
        let trailing_hours = |end: usize| if tokens.get(end) == Some(&"hours") { end + 1 } else { end };
        if tokens[i] == "0" && tokens.get(i + 2) == Some(&"hundred") {
            if let Some(n) = tokens.get(i + 1).and_then(|t| small_number(t)).filter(|n| *n < 10 && tokens[i + 1].len() == 1) {
                return finish(i, trailing_hours(i + 3), n, true);
            }
        }
        if let Some(n) = small_number(tokens[i]).filter(|_| tokens.get(i + 1) == Some(&"hundred")) {
            return finish(i, trailing_hours(i + 2), n, true);
        }
    }
    for (i, t) in tokens.iter().enumerate() {
        let spaced = small_number(t).filter(|_| tokens.get(i + 1) == Some(&"oclock"));
        if let Some(n) = spaced {
            return finish(i, i + 2, n, true);
        }
        if let Some((n, "oclock")) = number_with_suffix(t) {
            return finish(i, i + 1, n, true);
        }
    }
    for (i, t) in tokens.iter().enumerate() {
        if (3..=4).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()) {
            let n: u32 = t.parse().unwrap_or(0);
            if (100..=2400).contains(&n) && n % 100 < 60 {
                return finish(i, i + 1, n / 100, n.is_multiple_of(100));
            }
        }
    }
    for (i, t) in tokens.iter().enumerate() {
        if *t == "noon" {
            return finish(i, i + 1, 12, true);
        }
        if *t == "midnight" {
            let deadline = matches!(prep_before(i).as_deref(), Some("by" | "before" | "until" | "till"));
            return finish(i, i + 1, if deadline { 24 } else { 0 }, true);
        }
    }
    for (i, t) in tokens.iter().enumerate() {
        if i == 0 || !PREPOSITIONS.contains(&tokens[i - 1]) {
            continue;
        }
        let counts_something = matches!(tokens.get(i + 1), Some(&"hour" | &"hours" | &"hr" | &"hrs" | &"car" | &"cars" | &"boxcar" | &"boxcars"));
        if let Some(n) = small_number(t).filter(|_| !counts_something) {
            return finish(i, i + 1, n, true);
        }
    }
    (None, text.to_string())
}

/// Finds engine mentions ("e1", "e 1", "engine 1", "train 2") that name a known
/// engine id; returns them in order and the text with each replaced by `ENG`.
pub fn extract_engines(text: &str, known: &[String]) -> (Vec<String>, String) {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut found = Vec::new();
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let word = tokens[i];
        let spaced = matches!(word, "engine" | "train" | "e")
            .then(|| tokens.get(i + 1).filter(|t| t.len() == 1 && t.bytes().all(|b| b.is_ascii_digit())))
            .flatten();
        let attached = ["engine", "train", "e"].iter().find_map(|p| {
            word.strip_prefix(p).filter(|d| d.len() == 1 && d.bytes().all(|b| b.is_ascii_digit()))
        });
        let digit = spaced.copied().or(attached);
        match digit.map(|d| format!("E{d}")).filter(|id| known.contains(id)) {
            Some(id) => {
                found.push(id);
                rest.push("ENG".into());
                i += if spaced.is_some() { 2 } else { 1 };
            }
            None => {
                rest.push(word.to_string());
                i += 1;
            }
        }
    }
    (found, rest.join(" "))
}

/// The similarity of two strings, as difflib's `SequenceMatcher.ratio`:
/// twice the number of characters in their matching blocks over the total length.
fn similarity(a: &str, b: &str) -> f64 {
    fn matching(a: &[char], b: &[char]) -> usize {
        // The longest common block, then the same on both sides of it.
        let (mut best, mut ai, mut bi) = (0, 0, 0);
        for i in 0..a.len() {
            for j in 0..b.len() {
                let mut k = 0;
                while i + k < a.len() && j + k < b.len() && a[i + k] == b[j + k] {
                    k += 1;
                }
                if k > best {
                    (best, ai, bi) = (k, i, j);
                }
            }
        }
        if best == 0 {
            return 0;
        }
        best + matching(&a[..ai], &b[..bi]) + matching(&a[ai + best..], &b[bi + best..])
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    2.0 * matching(&a, &b) as f64 / (a.len() + b.len()) as f64
}

/// Finds station mentions in order, tolerating transcription slips.
///
/// `names` lists `(station id, lower-case display name)`. A token matches a name
/// exactly, or closely (similarity 0.8 or more and the same first letter); two
/// adjacent tokens are also tried joined, for splits such as "dans ville". A
/// station named twice in a row is reported once.
pub fn extract_stations(text: &str, names: &[(String, String)]) -> Vec<String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut candidates: Vec<(usize, String)> = tokens.iter().enumerate().map(|(i, t)| (i, t.to_string())).collect();
    candidates.extend((0..tokens.len().saturating_sub(1)).map(|i| (i, format!("{}{}", tokens[i], tokens[i + 1]))));
    candidates.sort();
    let mut found: Vec<String> = Vec::new();
    for (_, candidate) in candidates {
        let hit = names.iter().find(|(_, name)| {
            candidate == *name || (candidate.chars().next() == name.chars().next() && similarity(&candidate, name) >= 0.8)
        });
        if let Some((id, _)) = hit {
            if found.last() != Some(id) {
                found.push(id.clone());
            }
        }
    }
    found
}
