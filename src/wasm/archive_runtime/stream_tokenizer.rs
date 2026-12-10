//! Java StreamTokenizer over UTF-16 units supplied by the guest stream.

pub const RESET: i32 = 0;
pub const WORDS: i32 = 1;
pub const SPACE: i32 = 2;
pub const ORDINARY: i32 = 3;
pub const COMMENT: i32 = 4;
pub const QUOTE: i32 = 5;
pub const NUMBERS: i32 = 6;
pub const EOL_SIGNIFICANT: i32 = 7;
pub const BLOCK_COMMENTS: i32 = 8;
pub const LINE_COMMENTS: i32 = 9;
pub const LOWERCASE: i32 = 10;

pub const NOTHING: i32 = -4;
pub const WORD: i32 = -3;
pub const NUMBER: i32 = -2;
pub const EOF: i32 = -1;
pub const EOL: i32 = 10;
pub const NEED_INPUT: i32 = 1;
pub const LOWER_RESULT: i32 = 2;

const NEWLINE: i32 = b'\n' as i32;
const RETURN: i32 = b'\r' as i32;
const SLASH: i32 = b'/' as i32;
const STAR: i32 = b'*' as i32;
const MINUS: i32 = b'-' as i32;
const DOT: i32 = b'.' as i32;
const BACKSLASH: i32 = b'\\' as i32;
const ZERO: i32 = b'0' as i32;
const NINE: i32 = b'9' as i32;
const SEVEN: i32 = b'7' as i32;

const CT_WHITE: u8 = 1;
const CT_DIGIT: u8 = 2;
const CT_WORD: u8 = 4;
const CT_QUOTE: u8 = 8;
const CT_COMMENT: u8 = 16;

pub struct Step {
    pub status: i32,
    pub kind: i32,
    pub number: f64,
    pub text: Option<Vec<u16>>,
}

enum Lookahead {
    Read,
    SkipLf,
    Unit(i32),
}

enum Phase {
    Initial,
    LeadingLf,
    Token,
    AfterWhitespaceCr,
    AfterMinus,
    Number(Number),
    Word,
    Quote(i32),
    Escape(i32),
    Octal {
        quote: i32,
        value: i32,
        digits: i32,
        maximum: i32,
    },
    Slash,
    LineComment,
    BlockComment {
        previous_star: bool,
    },
    AfterBlockNewline {
        skip_lf: bool,
    },
}

#[derive(Default)]
struct Number {
    magnitude: f64,
    fractional: bool,
    digits: usize,
    negative: bool,
}

impl Number {
    fn take(&mut self, unit: i32) -> bool {
        if unit == DOT && !self.fractional {
            self.fractional = true;
        } else if (ZERO..=NINE).contains(&unit) {
            self.magnitude = self.magnitude * 10.0 + f64::from(unit - ZERO);
            self.digits += usize::from(self.fractional);
        } else {
            return false;
        }
        true
    }

    fn value(self) -> f64 {
        let mut divisor = 1.0;
        for _ in 0..self.digits.min(309) {
            divisor *= 10.0;
        }
        let value = self.magnitude / divisor;
        if self.negative { -value } else { value }
    }
}

pub struct Tokenizer {
    syntax: [u8; 256],
    line: i32,
    lookahead: Lookahead,
    phase: Phase,
    current: i32,
    text: Vec<u16>,
    significant_eol: bool,
    block_comments: bool,
    line_comments: bool,
    lower: bool,
}

impl Default for Tokenizer {
    fn default() -> Self {
        let mut lexer = Self {
            syntax: [0; 256],
            line: 1,
            lookahead: Lookahead::Read,
            phase: Phase::Initial,
            current: NOTHING,
            text: Vec::new(),
            significant_eol: false,
            block_comments: false,
            line_comments: false,
            lower: false,
        };
        for (low, high) in [(b'A', b'Z'), (b'a', b'z'), (160, 255)] {
            lexer.configure(WORDS, i32::from(low), i32::from(high));
        }
        lexer.configure(SPACE, 0, i32::from(b' '));
        lexer.configure(COMMENT, SLASH, SLASH);
        for quote in [b'\'', b'"'] {
            lexer.configure(QUOTE, i32::from(quote), i32::from(quote));
        }
        lexer.configure(NUMBERS, 0, 0);
        lexer
    }
}

impl Tokenizer {
    pub fn configure(&mut self, operation: i32, low: i32, high: i32) {
        match operation {
            RESET => self.syntax.fill(0),
            NUMBERS => {
                self.syntax[b'-' as usize] |= CT_DIGIT;
                self.syntax[b'.' as usize] |= CT_DIGIT;
                for kind in &mut self.syntax[b'0' as usize..=b'9' as usize] {
                    *kind |= CT_DIGIT;
                }
            }
            EOL_SIGNIFICANT => self.significant_eol = low != 0,
            BLOCK_COMMENTS => self.block_comments = low != 0,
            LINE_COMMENTS => self.line_comments = low != 0,
            LOWERCASE => self.lower = low != 0,
            WORDS | SPACE | ORDINARY | COMMENT | QUOTE => {
                let low = low.max(0);
                let high = high.min(255);
                if low > high {
                    return;
                }
                let range = &mut self.syntax[low as usize..=high as usize];
                if operation == WORDS {
                    for kind in range {
                        *kind |= CT_WORD;
                    }
                } else {
                    range.fill(match operation {
                        SPACE => CT_WHITE,
                        COMMENT => CT_COMMENT,
                        QUOTE => CT_QUOTE,
                        _ => 0,
                    });
                }
            }
            _ => unreachable!("unknown stream tokenizer operation"),
        }
    }

    pub fn line(&self) -> i32 {
        self.line
    }

    pub fn is_quote(&self, symbol: i32) -> bool {
        self.category(symbol) & CT_QUOTE != 0
    }

    pub fn start(&mut self, current: i32) -> Step {
        self.current = current;
        self.text.clear();
        match self.lookahead {
            Lookahead::SkipLf => self.need(Phase::LeadingLf),
            Lookahead::Unit(unit) if unit >= 0 => {
                self.phase = Phase::Initial;
                self.feed(unit)
            }
            _ => self.need(Phase::Initial),
        }
    }

    pub fn feed(&mut self, unit: i32) -> Step {
        loop {
            match std::mem::replace(&mut self.phase, Phase::Initial) {
                Phase::LeadingLf if unit == NEWLINE => return self.need(Phase::Initial),
                Phase::Initial | Phase::LeadingLf => {
                    if unit < 0 {
                        return self.finish(EOF, 0.0, false);
                    }
                    self.current = unit;
                    self.lookahead = Lookahead::Read;
                    self.phase = Phase::Token;
                }
                Phase::AfterWhitespaceCr if unit == NEWLINE => return self.need(Phase::Token),
                Phase::AfterWhitespaceCr => self.phase = Phase::Token,
                Phase::Token => return self.token(unit),
                Phase::AfterMinus => {
                    if unit != DOT && !(ZERO..=NINE).contains(&unit) {
                        self.lookahead = Lookahead::Unit(unit);
                        return self.finish(MINUS, 0.0, false);
                    }
                    self.phase = Phase::Number(Number {
                        negative: true,
                        ..Number::default()
                    });
                }
                Phase::Number(mut number) => {
                    if number.take(unit) {
                        return self.need(Phase::Number(number));
                    }
                    self.lookahead = Lookahead::Unit(unit);
                    return self.finish(NUMBER, number.value(), false);
                }
                Phase::Word => {
                    if self.category(unit) & (CT_WORD | CT_DIGIT) != 0 {
                        self.text.push(unit as u16);
                        return self.need(Phase::Word);
                    }
                    self.lookahead = Lookahead::Unit(unit);
                    return self.finish(WORD, 0.0, true);
                }
                Phase::Quote(quote) => {
                    if unit == quote {
                        return self.finish(quote, 0.0, true);
                    }
                    if unit < 0 || matches!(unit, NEWLINE | RETURN) {
                        self.lookahead = Lookahead::Unit(unit);
                        return self.finish(quote, 0.0, true);
                    }
                    if unit == BACKSLASH {
                        return self.need(Phase::Escape(quote));
                    }
                    self.text.push(unit as u16);
                    return self.need(Phase::Quote(quote));
                }
                Phase::Escape(quote) => {
                    if (ZERO..=SEVEN).contains(&unit) {
                        let value = unit - ZERO;
                        let maximum = if value <= 3 { 3 } else { 2 };
                        return self.need(Phase::Octal {
                            quote,
                            value,
                            digits: 1,
                            maximum,
                        });
                    }
                    self.text.push(escaped(unit));
                    return self.need(Phase::Quote(quote));
                }
                Phase::Octal {
                    quote,
                    mut value,
                    mut digits,
                    maximum,
                } => {
                    if (ZERO..=SEVEN).contains(&unit) {
                        value = value * 8 + unit - ZERO;
                        digits += 1;
                        if digits < maximum {
                            return self.need(Phase::Octal {
                                quote,
                                value,
                                digits,
                                maximum,
                            });
                        }
                        self.text.push(value as u16);
                        return self.need(Phase::Quote(quote));
                    }
                    self.text.push(value as u16);
                    self.phase = Phase::Quote(quote);
                }
                Phase::Slash => {
                    if unit == STAR && self.block_comments {
                        return self.need(Phase::BlockComment {
                            previous_star: false,
                        });
                    }
                    if (unit == SLASH && self.line_comments)
                        || self.category(SLASH) & CT_COMMENT != 0
                    {
                        return self.need(Phase::LineComment);
                    }
                    self.lookahead = Lookahead::Unit(unit);
                    return self.finish(SLASH, 0.0, false);
                }
                Phase::LineComment => {
                    if unit < 0 {
                        return self.need(Phase::Initial);
                    }
                    if matches!(unit, NEWLINE | RETURN) {
                        self.phase = Phase::Initial;
                    } else {
                        return self.need(Phase::LineComment);
                    }
                }
                Phase::BlockComment { previous_star } => {
                    if previous_star && unit == SLASH {
                        return self.need(Phase::Initial);
                    }
                    if matches!(unit, NEWLINE | RETURN) {
                        self.line = self.line.wrapping_add(1);
                        return self.need(Phase::AfterBlockNewline {
                            skip_lf: unit == RETURN,
                        });
                    }
                    return self.block_content(unit);
                }
                Phase::AfterBlockNewline { skip_lf } => {
                    if skip_lf && unit == NEWLINE {
                        return self.need(Phase::AfterBlockNewline { skip_lf: false });
                    }
                    return self.block_content(unit);
                }
            }
        }
    }

    fn token(&mut self, unit: i32) -> Step {
        if unit < 0 {
            return self.finish(EOF, 0.0, false);
        }
        let category = self.category(unit);
        if category & CT_WHITE != 0 {
            if matches!(unit, NEWLINE | RETURN) {
                self.line = self.line.wrapping_add(1);
                if self.significant_eol {
                    if unit == RETURN {
                        self.lookahead = Lookahead::SkipLf;
                    }
                    return self.finish(EOL, 0.0, false);
                }
            }
            return self.need(if unit == RETURN {
                Phase::AfterWhitespaceCr
            } else {
                Phase::Token
            });
        }
        if category & CT_DIGIT != 0 {
            if unit == MINUS {
                return self.need(Phase::AfterMinus);
            }
            let mut number = Number::default();
            number.take(unit);
            return self.need(Phase::Number(number));
        }
        if category & CT_WORD != 0 {
            self.text.push(unit as u16);
            return self.need(Phase::Word);
        }
        if category & CT_QUOTE != 0 {
            self.current = unit;
            return self.need(Phase::Quote(unit));
        }
        if unit == SLASH && (self.line_comments || self.block_comments) {
            return self.need(Phase::Slash);
        }
        if category & CT_COMMENT != 0 {
            return self.need(Phase::LineComment);
        }
        self.finish(unit, 0.0, false)
    }

    fn block_content(&mut self, unit: i32) -> Step {
        if unit < 0 {
            self.finish(EOF, 0.0, false)
        } else {
            self.need(Phase::BlockComment {
                previous_star: unit == STAR,
            })
        }
    }

    fn category(&self, unit: i32) -> u8 {
        if unit < 0 {
            CT_WHITE
        } else {
            self.syntax.get(unit as usize).copied().unwrap_or(CT_WORD)
        }
    }

    fn need(&mut self, phase: Phase) -> Step {
        self.phase = phase;
        Step {
            status: NEED_INPUT,
            kind: self.current,
            number: 0.0,
            text: None,
        }
    }

    fn finish(&mut self, kind: i32, number: f64, text: bool) -> Step {
        self.current = kind;
        Step {
            kind,
            number,
            status: if kind == WORD && self.lower {
                LOWER_RESULT
            } else {
                0
            },
            text: text.then(|| std::mem::take(&mut self.text)),
        }
    }
}

fn escaped(unit: i32) -> u16 {
    let value = match u8::try_from(unit) {
        Ok(b'a') => 7,
        Ok(b'b') => 8,
        Ok(b'f') => 12,
        Ok(b'n') => 10,
        Ok(b'r') => 13,
        Ok(b't') => 9,
        Ok(b'v') => 11,
        _ => unit,
    };
    value as u16
}
