//! OpenJDK compact patterns by release and locale. Share pattern sets between
//! aliases, and parse only the sets selected by a Java application.
use super::*;

type Index = HashMap<(i32, bool), HashMap<&'static str, usize>>;
struct Row {
    data: &'static str,
    parsed: OnceLock<Compact>,
}
static DATA: LazyLock<(Index, Vec<Row>)> = LazyLock::new(|| {
    let mut index = Index::new();
    let mut rows = Vec::new();
    for line in include_str!("../../../../runtime_data/compact-formats.tsv").lines() {
        let mut parts = line.splitn(4, '\t');
        let release = parts.next().unwrap().parse().unwrap();
        let long = parts.next() == Some("LONG");
        let tags = parts.next().unwrap();
        for tag in tags.split(',') {
            index
                .entry((release, long))
                .or_default()
                .insert(tag, rows.len());
        }
        rows.push(Row {
            data: parts.next().unwrap(),
            parsed: OnceLock::new(),
        });
    }
    (index, rows)
});

pub(super) struct Compact {
    release: i32,
    rules: &'static str,
    patterns: Vec<Vec<Pattern>>,
}

struct Pattern {
    category: &'static str,
    prefix: String,
    suffix: String,
    power: i32,
    digits: bool,
}

fn patterns(index: usize, text: &'static str) -> Vec<Pattern> {
    let text = text.trim_start_matches('{').trim_end_matches('}');
    let mut result = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        // Category boundaries are spaces followed by a plural keyword.
        // Quoted spaces, including those in the middle of a suffix, are literal.
        let end = rest
            .match_indices(' ')
            .find(|(i, _)| {
                rest[i + 1..]
                    .split_once(':')
                    .is_some_and(|(word, _)| word.chars().all(|c| c.is_ascii_alphanumeric()))
            })
            .map_or(rest.len(), |(i, _)| i);
        let token = &rest[..end];
        rest = rest[end..].trim_start_matches(' ');
        let (category, raw) = token.split_once(':').unwrap_or(("other", token));
        let raw = raw.split(';').next().unwrap();
        let raw = raw.replace("''", "\0").replace('\'', "").replace('\0', "'");
        let first = raw.find('0').unwrap_or(raw.len());
        let width = raw[first..].bytes().take_while(|&b| b == b'0').count();
        let prefix = raw[..first].to_owned();
        let suffix = raw[first + width..].to_owned();
        let power = if prefix.is_empty() && suffix.is_empty() {
            0
        } else {
            (index + 1).saturating_sub(width.max(1)) as i32
        };
        result.push(Pattern {
            category,
            prefix,
            suffix,
            power,
            digits: width != 0,
        });
    }
    result
}

impl Decimal {
    pub(in crate::runtime_cli::archive::message_format) fn format_coefficient(
        &self,
        symbols: &Symbols,
        coefficient: &str,
        scale: i32,
        decimal: bool,
        pos: &mut Position,
    ) -> Option<String> {
        let Some(compact) = self.compact else {
            return self.format_exact(symbols, coefficient, scale, pos);
        };
        // CompactNumberFormat rounds the absolute BigDecimal to the minimum
        // fraction count before it selects the divisor. Avoid padding zeroes.
        let places = self.min_fraction as i32;
        if decimal && scale > places {
            let digits = coefficient.trim_start_matches('-').as_bytes();
            let (keep, increment) = super::super::super::big_decimal::round_digits(
                digits,
                (scale - places) as usize,
                self.rounding,
                false,
            )
            .ok()?;
            let mut rounded = digits[..keep].to_vec();
            if increment {
                let mut carry = true;
                for digit in rounded.iter_mut().rev() {
                    if *digit < b'9' {
                        *digit += 1;
                        carry = false;
                        break;
                    }
                    *digit = b'0';
                }
                if carry {
                    rounded.insert(0, b'1');
                }
            }
            if rounded.is_empty() {
                rounded.push(b'0');
            }
            if coefficient.starts_with('-') {
                rounded.insert(0, b'-');
            }
            return compact.format(
                self,
                symbols,
                std::str::from_utf8(&rounded).ok()?,
                places,
                true,
                pos,
            );
        }
        compact.format(
            self,
            symbols,
            coefficient,
            scale,
            decimal || coefficient.parse::<i64>().is_err(),
            pos,
        )
    }

    pub(in crate::runtime_cli::archive::message_format) fn compact(
        symbols: &Symbols,
        long: bool,
    ) -> Option<Self> {
        let (release, locale) = symbols.locale;
        let table = DATA.0.get(&(release, long))?;
        let index = table
            .get(locale)
            .or_else(|| table.get(locale.split('-').next()?))
            .or_else(|| table.get("und"))?;
        let row = &DATA.1[*index];
        let compact = row.parsed.get_or_init(|| {
            let mut fields = row.data.split('\t');
            Compact {
                release,
                rules: fields.next().unwrap(),
                patterns: fields.enumerate().map(|(i, s)| patterns(i, s)).collect(),
            }
        });
        let mut decimal = Decimal::compile("0").ok()?;
        decimal.max_integer = 309;
        decimal.compact = Some(compact);
        Some(decimal)
    }
}

// The JDK data uses CLDR's disjunctions of conjunctions, with integer
// ranges and optional modulus. CompactNumberFormat uses the same numeric
// operand for i and n and zero for the remaining operands.
fn plural(rules: &str, n: f64) -> &str {
    let matches = |relation: &str| -> Option<bool> {
        let (left, right) = relation
            .split_once(" = ")
            .or_else(|| relation.split_once(" != "))?;
        let (key, modulus) = left
            .split_once(" % ")
            .map_or((left, None), |(k, m)| (k, Some(m)));
        let mut x = match key {
            "i" | "n" => n,
            "v" | "w" | "f" | "t" | "e" => 0.0,
            _ => return None,
        };
        if let Some(m) = modulus {
            x %= m.parse::<f64>().ok()?;
        }
        let hit = x.fract() == 0.0
            && right.split(',').any(|range| {
                let (a, b) = range.split_once("..").unwrap_or((range, range));
                a.parse::<f64>().is_ok_and(|v| x >= v) && b.parse::<f64>().is_ok_and(|v| x <= v)
            });
        Some(hit != relation.contains(" != "))
    };
    for rule in rules.split(';') {
        if let Some((name, expr)) = rule.split_once(':')
            && expr.split(" or ").any(|clause| {
                clause
                    .split(" and ")
                    .all(|term| matches(term) == Some(true))
            })
        {
            return name;
        }
    }
    "other"
}

impl Compact {
    fn fallback(symbols: &Symbols) -> Decimal {
        let mut f = symbols.decimal(&Style::Number).clone();
        f.max_fraction = 0;
        f.min_fraction = 0;
        f
    }

    pub(super) fn format(
        &self,
        settings: &Decimal,
        symbols: &Symbols,
        coefficient: &str,
        scale: i32,
        fixed_scale: bool,
        pos: &mut Position,
    ) -> Option<String> {
        let negative = coefficient.starts_with('-');
        let digits = coefficient.trim_start_matches('-');
        let value = digits.parse::<f64>().ok()? * 10f64.powi(scale.saturating_neg());
        let order = (digits.len() as i64 - 1 - i64::from(scale)).max(0) as usize;
        let mut index = order.min(self.patterns.len().checked_sub(1)?);
        if order < 3 && value.round_ties_even() >= 1000.0 {
            index = 3;
        }
        let mut group = self.patterns.get(index)?;
        let power = |group: &[Pattern]| {
            group
                .iter()
                .find(|p| p.category == "other")
                .map_or(0, |p| p.power)
        };
        let mut divisor = power(group);
        let mut scaled = value / 10f64.powi(divisor);
        if self.release >= 21
            && !group.is_empty()
            && let Some(next) = self.patterns.get(index + 1)
        {
            let next_power = power(next);
            if next_power > divisor
                && (scaled * 10.0).round_ties_even() / 10.0 == 10f64.powi(next_power - divisor)
            {
                group = next;
                divisor = next_power;
                scaled = value / 10f64.powi(divisor);
            }
        }
        if divisor == 0 || digits == "0" {
            return Self::fallback(symbols).format_exact(symbols, coefficient, scale, pos);
        }
        let mut decimal = settings.clone();
        decimal.compact = None;
        if fixed_scale {
            decimal.max_fraction = decimal.min_fraction;
        }
        let mut inner = Position::new(pos.selector);
        let mut number =
            decimal.format_exact(symbols, digits, scale.checked_add(divisor)?, &mut inner)?;
        let category = if group.len() == 1 {
            "other"
        } else {
            // Earlier JDKs divide BigDecimal.valueOf(double) at the
            // dividend's scale, which can be negative in scientific notation.
            let factor = if self.release < 25 && value >= 1e7 && value.is_finite() {
                let repr = format!("{value:e}");
                let (mantissa, exp) = repr.split_once('e')?;
                let places = mantissa.split_once('.').map_or(1, |(_, f)| f.len() as i32);
                10f64.powi(places - exp.parse::<i32>().ok()?)
            } else {
                10.0
            };
            let rounded = (scaled * factor).round_ties_even() / factor;
            let n = if self.release < 21 || (self.release == 21 && settings.max_fraction == 0) {
                rounded.trunc()
            } else if settings.max_fraction == 0 {
                scaled.round_ties_even()
            } else {
                rounded
            };
            plural(self.rules, n)
        };
        let pattern = group
            .iter()
            .find(|p| p.category == category)
            .or_else(|| group.iter().find(|p| p.category == "other"))?;
        let mut text = String::new();
        if negative {
            text.push_str(&symbols.minus);
            pos.record(Field::Sign, 0, text.len());
        }
        text.push_str(&pattern.prefix);
        if !text.is_empty() {
            pos.record(Field::Prefix, 0, text.len());
        }
        if !pattern.digits {
            number.clear();
        }
        if pattern.digits
            && let Some((start, end)) = inner.span
        {
            pos.span = Some((start + text.len(), end + text.len()));
        }
        text.push_str(&number);
        let start = text.len();
        text.push_str(&pattern.suffix);
        if text.len() > start {
            pos.record(Field::Suffix, start, text.len());
        }
        Some(text)
    }

    pub(super) fn parse(
        &self,
        settings: &Decimal,
        symbols: &Symbols,
        source: &[u16],
        integer_only: bool,
        exact: bool,
    ) -> Option<(Parsed, usize)> {
        // Most locales use suffixes only. Parse the numeric part once,
        // then look for the longest matching unit at its UTF-16 end.
        let mut best = settings.parse_number(symbols, source, integer_only, exact);
        let numeric_end = best.as_ref().map_or(0, |(_, n)| *n);
        let mut power = 0;
        for pattern in self
            .patterns
            .iter()
            .flatten()
            .filter(|p| p.power > 0 && p.digits)
        {
            if pattern.prefix.is_empty() {
                if numeric_end == 0 {
                    continue;
                }
                let mut end = numeric_end;
                if pattern.suffix.encode_utf16().all(|unit| {
                    end += 1;
                    source.get(end - 1) == Some(&unit)
                }) && let Some((_, len)) = &mut best
                    && end > *len
                {
                    *len = end;
                    power = pattern.power;
                }
            } else {
                let mut plain = settings.clone();
                plain.positive.before = pattern.prefix.chars().map(AffixPart::Text).collect();
                plain.positive.after = pattern.suffix.chars().map(AffixPart::Text).collect();
                if let Some(candidate) = plain.parse_number(symbols, source, integer_only, exact)
                    && best.as_ref().is_none_or(|(_, n)| *n < candidate.1)
                {
                    best = Some(candidate);
                    power = pattern.power;
                }
            }
        }
        let (parsed, len) = best?;
        if power == 0 {
            return Some((parsed, len));
        }
        let value = match parsed {
            Parsed::Exact(mut text, _) => {
                // Multiplication by an integer retains the parsed scale.
                let frac = text.split_once('.').map_or(0, |(_, f)| f.len());
                text.retain(|c| c != '.');
                text.extend(std::iter::repeat_n('0', power as usize));
                if frac > 0 {
                    text.insert(text.len() - frac, '.');
                }
                Parsed::Exact(text, 1)
            }
            Parsed::Primitive(number) => {
                let n = match number {
                    Number::Int(i) => {
                        if let Some(product) = 10_i64
                            .checked_pow(power as u32)
                            .and_then(|m| i.checked_mul(m))
                        {
                            return Some((Parsed::Primitive(Number::Int(product)), len));
                        }
                        i as f64
                    }
                    Number::Float(f) => f,
                } * 10f64.powi(power);
                let integral = n.fract() == 0.0
                    && n < i64::MAX as f64
                    && n >= i64::MIN as f64
                    && (n != 0.0 || !n.is_sign_negative());
                Parsed::Primitive(if integral {
                    Number::Int(n as i64)
                } else {
                    Number::Float(n)
                })
            }
        };
        Some((value, len))
    }
}
