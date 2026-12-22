pub(crate) const MAX_SCHEDULE_LEN: usize = 128;

pub(crate) const MAX_FIELD_LEN: usize = 64;

pub(crate) const MONTH_NAMES: &[(&str, u32)] = &[
    ("jan", 1),
    ("january", 1),
    ("feb", 2),
    ("february", 2),
    ("mar", 3),
    ("march", 3),
    ("apr", 4),
    ("april", 4),
    ("may", 5),
    ("jun", 6),
    ("june", 6),
    ("jul", 7),
    ("july", 7),
    ("aug", 8),
    ("august", 8),
    ("sep", 9),
    ("september", 9),
    ("oct", 10),
    ("october", 10),
    ("nov", 11),
    ("november", 11),
    ("dec", 12),
    ("december", 12),
];

pub(crate) struct CronField {
    pub(crate) name: &'static str,
    pub(crate) min: u32,
    pub(crate) max: u32,
    pub(crate) names: &'static [(&'static str, u32)],
    pub(crate) any: bool,
    pub(crate) hint: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Atom {
    Num(u32),
    Named(u32),
}

impl Atom {
    fn ordinal(self) -> u32 {
        match self {
            Atom::Num(n) | Atom::Named(n) => n,
        }
    }
}

// The largest field value is 59. A single word also deduplicates lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Values(u64);

impl Values {
    pub(crate) fn extend(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub(crate) fn insert_weekday(&mut self, name: &str, field: &CronField) -> Result<(), String> {
        let weekday = parse_atom(name, field)?.ordinal() % 7;
        self.0 |= 1 << weekday;
        Ok(())
    }

    pub(crate) fn contains(self, value: u32) -> bool {
        self.0 & (1 << value) != 0
    }

    pub(crate) fn fold_sunday(&mut self) {
        if self.contains(7) {
            self.0 = (self.0 & !(1 << 7)) | 1;
        }
    }

    pub(crate) fn len(self) -> u64 {
        self.0.count_ones().into()
    }

    pub(crate) fn iter(self) -> impl DoubleEndedIterator<Item = u32> {
        (0..64).filter(move |&v| self.contains(v))
    }
}

pub(crate) fn expand_field(spec: &str, field: &CronField) -> Result<Values, String> {
    let mut values = Values::default();
    for item in spec.split(',') {
        if item.is_empty() {
            return Err("empty list item".into());
        }
        let (base, step) = match item.split_once('/') {
            Some((b, s)) => (b, Some(parse_step(s)?)),
            None => (item, None),
        };
        let (lo, hi) = if base == "*" || (field.any && base == "?") {
            (field.min, field.max)
        } else if let Some((a, b)) = base.split_once('-') {
            let a = parse_atom(a, field)?;
            let b = parse_atom(b, field)?;
            if matches!(a, Atom::Num(_)) != matches!(b, Atom::Num(_)) {
                return Err(format!("range {base:?} must use two names or two numbers"));
            }
            if a.ordinal() > b.ordinal() {
                return Err(format!("range {base:?} runs backwards"));
            }
            (a.ordinal(), b.ordinal())
        } else {
            match (parse_atom(base, field)?, step) {
                // `n/step` starts at n and runs to the field's maximum.
                (Atom::Num(n), Some(_)) => (n, field.max),
                (Atom::Num(n), None) => (n, n),
                (Atom::Named(n), None) => (n, n),
                (Atom::Named(_), Some(_)) => {
                    return Err(format!(
                        "a step on {base:?} needs a range, such as mon-fri/2"
                    ))
                }
            }
        };
        let step = step.unwrap_or(1);
        for n in (lo..=hi).step_by(step as usize) {
            values.0 |= 1 << n;
        }
    }
    Ok(values)
}

fn parse_atom(s: &str, field: &CronField) -> Result<Atom, String> {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic()) {
        if field.names.is_empty() {
            return Err(format!(
                "expected a number in the {} field, got {s:?}",
                field.name
            ));
        }
        let lower = s.to_ascii_lowercase();
        return match field.names.iter().find(|(n, _)| *n == lower) {
            Some(&(_, ordinal)) => Ok(Atom::Named(ordinal)),
            None => Err(format!("unknown {} name {s:?}", field.name)),
        };
    }
    Ok(Atom::Num(parse_num(s, field)?))
}

fn parse_num(s: &str, field: &CronField) -> Result<u32, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("{s:?} is not a number"));
    }
    let n: u32 = s.parse().map_err(|_| format!("{s:?} is out of range"))?;
    if n < field.min || n > field.max {
        return Err(format!(
            "{n} is outside {}-{}{}",
            field.min, field.max, field.hint
        ));
    }
    Ok(n)
}

fn parse_step(s: &str) -> Result<u32, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("step {s:?} is not a number"));
    }
    let n: u32 = s
        .parse()
        .map_err(|_| format!("step {s:?} is out of range"))?;
    if n == 0 {
        return Err("step must be positive".into());
    }
    Ok(n)
}
