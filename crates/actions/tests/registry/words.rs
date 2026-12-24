//! The words that people get to see.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use serde_json::Value;

/// Every text in an entry with the way to it, such as `/operations/0/title`. It
/// walks the parsed entry, so neither an escaped character nor a new field can
/// hide.
pub fn texts(value: &Value) -> Vec<(String, &str)> {
    fn walk<'a>(value: &'a Value, path: &str, found: &mut Vec<(String, &'a str)>) {
        match value {
            Value::String(text) => found.push((path.to_owned(), text)),
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    walk(item, &format!("{path}/{index}"), found);
                }
            }
            Value::Object(fields) => {
                for (name, field) in fields {
                    walk(field, &format!("{path}/{name}"), found);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    let mut found = Vec::new();
    walk(value, "", &mut found);
    found
}

/// What is wrong with a text, apart from its length.
pub fn faults(text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    // em-dash-ok: it is what this refuses.
    if text.contains(['\u{2013}', '\u{2014}']) {
        faults.push("has a long dash".to_owned());
    }
    if text.contains(';') {
        faults.push("has a semicolon".to_owned());
    }
    if let Some(name) = banned_name(text) {
        faults.push(format!("names {name}"));
    }
    let words = text.split(|letter: char| !letter.is_alphabetic());
    let uk = words.filter(|word| is_uk_spelling(&word.to_lowercase()));
    faults.extend(uk.map(|word| format!("has the UK spelling {word}")));
    faults
}

/// The names from `action-rules.md` and those of the launchers that Sneck takes
/// nothing from. Capitals, spaces and hyphens do not hide one.
fn banned_name(text: &str) -> Option<&'static str> {
    static SQUEEZED: LazyLock<Vec<(&str, String)>> =
        LazyLock::new(|| BANNED.iter().map(|name| (*name, squeeze(name))).collect());
    let text = squeeze(text);
    let mut names = SQUEEZED.iter();
    let found = names.find(|(_, squeezed)| text.contains(squeezed))?;
    Some(found.0)
}

const BANNED: [&str; 13] = [
    "Pomodoro",
    "Magic 8",
    "Magic eight",
    "TypeRacer",
    "Zalgo",
    "SpongeBob",
    "Diceware",
    "whatthecommit",
    "Raycast",
    "Vicinae",
    "OpenRay",
    "SuperCmd",
    "PowerToys",
];

fn squeeze(text: &str) -> String {
    let kept = text.chars().filter(|letter| letter.is_alphanumeric());
    kept.collect::<String>().to_lowercase()
}

/// Goes by endings and not only by known words, so a new word that is fine can
/// need a place in one of the exceptions.
fn is_uk_spelling(word: &str) -> bool {
    /// Whether one of the endings, taken off, leaves a stem that fits.
    fn leaves(word: &str, endings: &str, fits: impl Fn(&str) -> bool) -> bool {
        let mut stems = endings.split(' ').filter_map(|end| word.strip_suffix(end));
        stems.any(&fits) || fits(word)
    }

    let has_our = leaves(
        word,
        "s ed ing er ers able ful ite ites less y hood",
        |stem| stem.ends_with("our") && !FINE_WITH_OUR.contains(stem),
    );
    let has_ise = [
        "isation", "isations", "ise", "ised", "iser", "isers", "ises", "ising",
    ]
    .iter()
    .filter_map(|end| word.strip_suffix(end))
    .any(|stem| !FINE_WITH_ISE.contains(&*format!("{stem}ise")));
    let has_yse = ["yse", "ysed", "yser", "yses", "ysing"]
        .iter()
        .any(|end| word.ends_with(end));
    let has_re = leaves(word, "s d", |stem| {
        [
            "metre", "litre", "centre", "fibre", "theatre", "calibre", "sabre", "spectre",
            "lustre", "meagre",
        ]
        .iter()
        .any(|end| stem.ends_with(end))
    });
    let has_two_l = ["led", "ler", "lers", "ling"]
        .iter()
        .filter_map(|end| word.strip_suffix(end))
        .any(|stem| ONE_L.contains(stem.strip_prefix("un").unwrap_or(stem)));
    has_our || has_ise || has_yse || has_re || has_two_l || OTHERS.contains(word)
}

static FINE_WITH_OUR: Words = LazyLock::new(|| {
    words(
        "contour detour devour downpour flour four glamour hour our outpour \
    pour scour sour tour your",
    )
});

static FINE_WITH_ISE: Words = LazyLock::new(|| {
    words(
        "advertise advise appraise arise braise bruise clockwise comprise \
    compromise concise cruise demise despise devise disguise enterprise excise exercise expertise \
    franchise guise improvise likewise merchandise noise otherwise paradise poise praise precise \
    premise promise raise revise rise supervise surprise televise tortoise turquoise wise",
    )
});

/// Verbs that keep one L in the US.
static ONE_L: Words = LazyLock::new(|| {
    words("cancel channel counsel dial fuel label level model signal travel tunnel")
});

static OTHERS: Words = LazyLock::new(|| {
    words(
        "aeroplane aeroplanes ageing aluminium amongst analogue artefact artefacts catalogue \
    catalogues catalogued cheque cheques cosy defence defences enrol enrols enrolment enrolments \
    focussed focussing fulfil fulfils fulfilment grey greyed greys greyscale instalment \
    instalments jewellery judgement judgements kerb kerbs learnt licence licences manoeuvre \
    manoeuvres marvellous maths mould moulds mouldy moustache moustaches offence offences plough \
    ploughs practise practised practises practising pretence pretences programme programmes \
    pyjamas sceptic sceptical sceptics skilful sombre spelt storey storeys towards tyre tyres \
    whilst",
    )
});

type Words = LazyLock<BTreeSet<&'static str>>;

fn words(list: &'static str) -> BTreeSet<&'static str> {
    list.split_whitespace().collect()
}
