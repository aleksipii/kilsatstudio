//! Finnish text as it is read aloud: digits, units and common abbreviations become
//! words, so the voice (eSpeak misreads `25 €`, `5 km` or `esim.`) and the text
//! mouth estimate (which has no shapes for digits) get the same words. Captions
//! keep the written text.
//!
//! Numbers are read in the nominative and ordinals as plain numbers: nothing
//! here inflects. Text with nothing to expand is returned unchanged.

const ONES: [&str; 10] = [
    "nolla",
    "yksi",
    "kaksi",
    "kolme",
    "neljä",
    "viisi",
    "kuusi",
    "seitsemän",
    "kahdeksan",
    "yhdeksän",
];

/// Unit symbol, form after exactly one, form after any other number.
/// Longer symbols come first where one is a prefix of another.
const UNITS: &[(&str, &str, &str)] = &[
    ("km/h", "kilometri tunnissa", "kilometriä tunnissa"),
    ("m/s", "metri sekunnissa", "metriä sekunnissa"),
    ("°C", "aste", "astetta"),
    ("°", "aste", "astetta"),
    ("%", "prosentti", "prosenttia"),
    ("€", "euro", "euroa"),
    ("$", "dollari", "dollaria"),
    ("£", "punta", "puntaa"),
    ("kg", "kilo", "kiloa"),
    ("mg", "milligramma", "milligrammaa"),
    ("g", "gramma", "grammaa"),
    ("km", "kilometri", "kilometriä"),
    ("cm", "senttimetri", "senttimetriä"),
    ("mm", "millimetri", "millimetriä"),
    ("min", "minuutti", "minuuttia"),
    ("ml", "millilitra", "millilitraa"),
    ("m", "metri", "metriä"),
    ("dl", "desilitra", "desilitraa"),
    ("l", "litra", "litraa"),
    ("h", "tunti", "tuntia"),
    ("s", "sekunti", "sekuntia"),
];

/// Written form (lower case) and reading.
const ABBREVIATIONS: &[(&str, &str)] = &[
    ("esim.", "esimerkiksi"),
    ("jne.", "ja niin edelleen"),
    ("yms.", "ynnä muuta sellaista"),
    ("ym.", "ynnä muuta"),
    ("mm.", "muun muassa"),
    ("ks.", "katso"),
    ("ts.", "toisin sanoen"),
    ("ns.", "niin sanottu"),
    ("puh.", "puhelin"),
    ("klo", "kello"),
    ("nro", "numero"),
    ("n.", "noin"),
];

/// Cardinal number in words; `n` is at most 999 999 999.
fn words(n: u64) -> String {
    let millions = n / 1_000_000;
    let thousands = n / 1000 % 1000;
    let rest = n % 1000;
    let mut parts = Vec::new();
    match millions {
        0 => {}
        1 => parts.push("miljoona".to_string()),
        m => parts.push(format!("{} miljoonaa", hundreds(m))),
    }
    let mut low = match thousands {
        0 => String::new(),
        1 => "tuhat".into(),
        t => format!("{}tuhatta", hundreds(t)),
    };
    low.push_str(&hundreds(rest));
    if !low.is_empty() {
        parts.push(low);
    }
    if parts.is_empty() {
        return ONES[0].into();
    }
    parts.join(" ")
}

/// 0..=999; zero is empty.
fn hundreds(n: u64) -> String {
    let mut out = match n / 100 {
        0 => String::new(),
        1 => "sata".into(),
        h => format!("{}sataa", ONES[h as usize]),
    };
    match n % 100 {
        0 => {}
        r @ 1..=9 => out.push_str(ONES[r as usize]),
        10 => out.push_str("kymmenen"),
        r @ 11..=19 => {
            out.push_str(ONES[(r - 10) as usize]);
            out.push_str("toista");
        }
        r => {
            out.push_str(ONES[(r / 10) as usize]);
            out.push_str("kymmentä");
            if r % 10 != 0 {
                out.push_str(ONES[(r % 10) as usize]);
            }
        }
    }
    out
}

/// A digit run: one number, or digit by digit when it starts with zero or is too
/// long to be a quantity.
fn number(digits: &str) -> String {
    let leading_zero = digits.len() > 1 && digits.starts_with('0');
    match digits.parse::<u64>() {
        Ok(n) if !leading_zero && digits.len() <= 9 => words(n),
        _ => digits
            .bytes()
            .map(|b| ONES[usize::from(b - b'0')])
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn digit_run(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// Leading unit symbol of `text`, not running into further letters or digits.
fn unit(text: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    UNITS.iter().find(|(symbol, ..)| {
        text.strip_prefix(symbol)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    })
}

/// Reads the number starting at `text` (with its unit or case ending) into `out`
/// and returns the bytes consumed.
fn read_number(text: &str, currency: Option<&str>, after_clock: bool, out: &mut String) -> usize {
    let mut end = digit_run(text);
    let mut digits = text[..end].to_string();
    // Thousands written with spaces: 1 000 000.
    if end <= 3 && !digits.starts_with('0') {
        while let Some(rest) = text[end..].strip_prefix([' ', '\u{a0}', '\u{202f}']) {
            if digit_run(rest) != 3 {
                break;
            }
            end = text.len() - rest.len() + 3;
            digits.push_str(&rest[..3]);
        }
    }
    // Clock time: 14:30, or 14.30 after "klo".
    let separator = text[end..].chars().next();
    if (separator == Some(':') || (after_clock && separator == Some('.')))
        && digits.len() <= 2
        && digit_run(&text[end + 1..]) == 2
    {
        let minutes = &text[end + 1..end + 3];
        out.push_str(&number(&digits));
        if minutes != "00" {
            out.push(' ');
            out.push_str(&number(minutes));
        }
        return end + 3;
    }
    let mut decimals = Vec::new();
    while let Some(c @ (',' | '.')) = text[end..].chars().next() {
        let n = digit_run(&text[end + 1..]);
        if n == 0 {
            break;
        }
        decimals.push((c, &text[end + 1..end + 1 + n]));
        end += 1 + n;
    }
    // A unit, either attached or one space away.
    let after = &text[end..];
    let gap = after.len() - after.strip_prefix([' ', '\u{a0}']).unwrap_or(after).len();
    let found = match currency {
        Some(symbol) => UNITS.iter().find(|(s, ..)| *s == symbol),
        None => unit(&after[gap..]),
    };
    if let Some((symbol, ..)) = found.filter(|_| currency.is_none()) {
        end += gap + symbol.len();
    }
    let one = digits == "1" && decimals.is_empty();
    // Money with two decimals is read as whole units and cents.
    match (found, decimals.as_slice()) {
        (Some((symbol @ ("€" | "$" | "£"), single, many)), [(_, cents)])
            if cents.len() == 2 && *symbol != "£" =>
        {
            out.push_str(&number(&digits));
            out.push(' ');
            out.push_str(if digits == "1" { single } else { many });
            if *cents != "00" {
                let cents = cents.trim_start_matches('0');
                out.push(' ');
                out.push_str(&number(cents));
                out.push_str(if cents == "1" { " sentti" } else { " senttiä" });
            }
            return end;
        }
        _ => {
            out.push_str(&number(&digits));
            for (separator, part) in &decimals {
                out.push_str(if *separator == ',' {
                    " pilkku "
                } else {
                    " piste "
                });
                out.push_str(&number(part));
            }
        }
    }
    // Case ending written after a colon: 25:llä, 50 %:n.
    let ending: String = text[end..]
        .strip_prefix(':')
        .map(|rest| rest.chars().take_while(|c| c.is_alphabetic()).collect())
        .unwrap_or_default();
    if let Some((symbol, single, many)) = found {
        out.push(' ');
        match ending.as_str() {
            "" => out.push_str(if one { single } else { many }),
            "n" if *symbol == "%" => out.push_str("prosentin"),
            _ => {
                out.push_str(single);
                out.push_str(&ending);
            }
        }
    } else {
        out.push_str(&ending);
    }
    if !ending.is_empty() {
        end += 1 + ending.len();
    }
    // An ordinal's period ("1. kerros") would otherwise read as a sentence end.
    let ordinal = found.is_none()
        && decimals.is_empty()
        && text[end..]
            .strip_prefix(". ")
            .is_some_and(|rest| rest.starts_with(char::is_lowercase));
    end + usize::from(ordinal)
}

/// The abbreviation at the start of `text`, as `(bytes consumed, reading)`.
fn abbreviation(text: &str) -> Option<(usize, String)> {
    ABBREVIATIONS.iter().find_map(|(short, long)| {
        let head = text.get(..short.len())?;
        let mut first = short.chars();
        let capital: String = first
            .next()?
            .to_uppercase()
            .chain(first)
            .collect::<String>();
        // "Mm." is a hesitation, not "muun muassa".
        let capitalised = head == capital && *short != "mm.";
        if head != *short && !capitalised {
            return None;
        }
        let rest = &text[short.len()..];
        if !short.ends_with('.') && rest.starts_with(char::is_alphanumeric) {
            return None;
        }
        // "n." is only "about" in front of a number.
        if *short == "n." && !rest.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let mut reading = long.to_string();
        if capitalised {
            let mut letters = long.chars();
            reading = letters
                .next()?
                .to_uppercase()
                .chain(letters)
                .collect::<String>();
        }
        // Keep the sentence end the abbreviation's period also marked.
        // Only the list endings can close a sentence; names often follow "mm.".
        if matches!(*short, "jne." | "ym." | "yms.")
            && (rest.is_empty()
                || rest
                    .strip_prefix(' ')
                    .is_some_and(|r| r.starts_with(char::is_uppercase)))
        {
            reading.push('.');
        }
        Some((short.len(), reading))
    })
}

/// `text` as a Finnish voice should read it.
pub fn spoken_form(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    // Put a space between an expansion and a letter or digit touching it.
    let push_word = |out: &mut String, word: &str| {
        if out.ends_with(char::is_alphanumeric) {
            out.push(' ');
        }
        out.push_str(word);
    };
    let mut after_clock = false;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        let boundary = !text[..at].ends_with(char::is_alphanumeric);
        let next = &rest[c.len_utf8()..];
        let digit_next = next.starts_with(|c: char| c.is_ascii_digit());
        if boundary {
            if let Some((used, reading)) = abbreviation(rest) {
                after_clock = reading.eq_ignore_ascii_case("kello");
                out.push_str(&reading);
                at += used;
                if text[at..].starts_with(char::is_alphanumeric) {
                    out.push(' ');
                }
                continue;
            }
        }
        let currency = matches!(c, '€' | '$' | '£') && digit_next;
        if c.is_ascii_digit() || currency {
            let symbol = currency.then(|| &rest[..c.len_utf8()]);
            let start = if currency { c.len_utf8() } else { 0 };
            let mut words = String::new();
            let used = start + read_number(&rest[start..], symbol, after_clock, &mut words);
            push_word(&mut out, &words);
            at += used;
            if text[at..].starts_with(char::is_alphanumeric) {
                out.push(' ');
            }
            after_clock = false;
            continue;
        }
        let sign = digit_next && (at == 0 || text[..at].ends_with([' ', '(', '\n']));
        match c {
            '-' | '−' if sign => out.push_str("miinus "),
            '+' if sign => out.push_str("plus "),
            '&' => {
                push_word(&mut out, "ja");
                if next.starts_with(char::is_alphanumeric) {
                    out.push(' ');
                }
            }
            '%' => push_word(&mut out, "prosenttia"),
            '€' => push_word(&mut out, "euroa"),
            _ => out.push(c),
        }
        after_clock &= c.is_whitespace();
        at += c.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(cases: &[(&str, &str)]) {
        for (written, spoken) in cases {
            assert_eq!(spoken_form(written), *spoken, "{written}");
            assert_eq!(spoken_form(spoken), *spoken, "not idempotent: {written}");
        }
    }

    #[test]
    fn plain_text_is_unchanged() {
        for text in [
            "",
            "Hei, Väinö! Tuuli tulee kukkakauppaan.",
            "Mm. Niin – ehkä... n. ylös, sillan yli (mm).",
            "Ainon kissa -ja koira- 'lainaus'",
        ] {
            assert_eq!(spoken_form(text), text);
        }
    }

    #[test]
    fn numbers_are_written_as_words() {
        check(&[
            ("0", "nolla"),
            ("7", "seitsemän"),
            ("10", "kymmenen"),
            ("11", "yksitoista"),
            ("25", "kaksikymmentäviisi"),
            ("101", "satayksi"),
            ("219", "kaksisataayhdeksäntoista"),
            ("1987", "tuhatyhdeksänsataakahdeksankymmentäseitsemän"),
            ("2024", "kaksituhattakaksikymmentäneljä"),
            ("1 000 000", "miljoona"),
            ("2 500 100", "kaksi miljoonaa viisisataatuhattasata"),
            ("007", "nolla nolla seitsemän"),
            (
                "1234567890",
                "yksi kaksi kolme neljä viisi kuusi seitsemän kahdeksan yhdeksän nolla",
            ),
            ("3,5", "kolme pilkku viisi"),
            ("3,05", "kolme pilkku nolla viisi"),
            ("2.0.1", "kaksi piste nolla piste yksi"),
            ("-5", "miinus viisi"),
            ("5-10", "viisi-kymmenen"),
            ("14:30", "neljätoista kolmekymmentä"),
            ("klo 14.05.", "kello neljätoista nolla viisi."),
            ("Klo 9:00", "Kello yhdeksän"),
            ("1. kerros", "yksi kerros"),
            ("Niitä on 3. Menen.", "Niitä on kolme. Menen."),
            ("5-vuotias", "viisi-vuotias"),
            ("A4 ja 3D", "A neljä ja kolme D"),
            ("25:llä eurolla", "kaksikymmentäviisillä eurolla"),
        ]);
    }

    #[test]
    fn units_prices_and_abbreviations_are_spoken() {
        check(&[
            ("25 euroa", "kaksikymmentäviisi euroa"),
            ("25 €", "kaksikymmentäviisi euroa"),
            ("25€.", "kaksikymmentäviisi euroa."),
            ("1 €", "yksi euro"),
            ("€25", "kaksikymmentäviisi euroa"),
            ("12,50 €", "kaksitoista euroa viisikymmentä senttiä"),
            ("1,01 €", "yksi euro yksi sentti"),
            ("50 %", "viisikymmentä prosenttia"),
            ("50 %:n ale", "viisikymmentä prosentin ale"),
            ("-5 °C", "miinus viisi astetta"),
            ("3 kg", "kolme kiloa"),
            ("1 km", "yksi kilometri"),
            ("100 km/h", "sata kilometriä tunnissa"),
            ("5 min", "viisi minuuttia"),
            ("2 h 10 s", "kaksi tuntia kymmenen sekuntia"),
            ("5 mm.", "viisi millimetriä."),
            ("5 metriä, 5 sanaa", "viisi metriä, viisi sanaa"),
            ("esim. näin", "esimerkiksi näin"),
            ("Esim. tämä", "Esimerkiksi tämä"),
            (
                "Omenat, päärynät jne.",
                "Omenat, päärynät ja niin edelleen.",
            ),
            ("mm. Aino ym. Menen.", "muun muassa Aino ynnä muuta. Menen."),
            ("n. 20 min", "noin kaksikymmentä minuuttia"),
            ("nro 7", "numero seitsemän"),
            ("Matti & Teppo", "Matti ja Teppo"),
        ]);
    }

    #[test]
    fn expanded_lines_get_a_moving_mouth() {
        let text = "Se maksaa 25 €, n. 3,5 kg klo 14:30 & 50 %.";
        assert!(crate::finnish::estimate(text, 96_000, 0, 96_000).is_err());
        let track = crate::finnish::estimate(&spoken_form(text), 96_000, 0, 96_000).unwrap();
        assert!(track.cues.len() > 40);
    }
}
