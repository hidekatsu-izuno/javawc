use crate::java::identifier::digit_value;

use super::{DiagnosticKind, Number, NumberKind, Scanner};

impl Scanner<'_> {
    pub(super) fn number(&mut self, leading_dot: bool) -> Number {
        let start = self.position;
        let mut spelling = String::new();
        let mut radix = match self.ascii(0) {
            Some(b'0') => match self.ascii(1) {
                Some(b'x' | b'X') => 16,
                Some(b'b' | b'B') => 2,
                _ => 8,
            },
            _ => 10,
        };

        if matches!(radix, 2 | 16) {
            self.numeric_ascii(&mut spelling);
            self.numeric_ascii(&mut spelling);
            self.illegal_underscores();
        } else if radix == 8 {
            self.numeric_ascii(&mut spelling);
            let separator = self.position;
            while self.ascii(0) == Some(b'_') {
                self.position += 1;
            }
            if self.position != separator && self.digit(10, 0).is_none() {
                self.report(DiagnosticKind::IllegalUnderscore, separator, separator + 1);
            }
        }
        let integer_digits = !leading_dot && self.digits(radix.max(10), &mut spelling);
        let dot = radix != 2 && self.ascii(0) == Some(b'.');
        let fraction_digits = if dot {
            self.numeric_ascii(&mut spelling);
            self.illegal_underscores();
            self.digits(if radix == 16 { 16 } else { 10 }, &mut spelling)
        } else {
            false
        };
        let kind = if radix == 16 && (dot || matches!(self.ascii(0), Some(b'p' | b'P'))) {
            if !integer_digits && !fraction_digits {
                self.report(DiagnosticKind::InvalidHexNumber, start, self.position);
                NumberKind::Int
            } else {
                if matches!(self.ascii(0), Some(b'p' | b'P')) {
                    self.exponent(start, &mut spelling);
                } else {
                    self.report(DiagnosticKind::MalformedFloatingPoint, start, self.position);
                }
                self.float_suffix(&mut spelling)
            }
        } else if matches!(radix, 8 | 10)
            && (dot || matches!(self.ascii(0), Some(b'e' | b'E' | b'd' | b'D' | b'f' | b'F')))
        {
            if matches!(self.ascii(0), Some(b'e' | b'E')) {
                let mantissa_length = spelling.len();
                if !self.exponent(start, &mut spelling) {
                    spelling.truncate(mantissa_length);
                }
            }
            radix = 10;
            self.float_suffix(&mut spelling)
        } else {
            if !integer_digits {
                match radix {
                    2 => self.report(DiagnosticKind::InvalidBinaryNumber, start, self.position),
                    16 => self.report(DiagnosticKind::InvalidHexNumber, start, self.position),
                    _ => {}
                }
            }
            if matches!(self.ascii(0), Some(b'l' | b'L')) {
                self.numeric_ascii(&mut spelling);
                NumberKind::Long
            } else {
                NumberKind::Int
            }
        };
        Number {
            kind,
            radix,
            spelling,
        }
    }

    /// Java's numeric syntax starts with ASCII digits, with a diagnostic for
    /// non-ASCII digits recognized by the JDK's character table.
    pub(super) fn digit(&self, radix: u8, offset: usize) -> Option<(char, usize, bool)> {
        if let Some(byte) = self.ascii(offset) {
            char::from(byte).to_digit(u32::from(radix))?;
            Some((char::from(byte), 1, true))
        } else {
            let (point, width) = self.point(offset)?;
            let digit = digit_value(point, self.release, i32::from(radix))?;
            Some((char::from_digit(digit, u32::from(radix))?, width, false))
        }
    }

    fn digits(&mut self, radix: u8, spelling: &mut String) -> bool {
        let mut seen = false;
        let mut last_separator = None;
        while let Some((digit, width, ascii)) = self.digit(radix, 0) {
            seen = true;
            spelling.push(digit);
            if !ascii {
                self.report(
                    DiagnosticKind::NonAsciiDigit,
                    self.position,
                    self.position + width,
                );
            }
            self.position += width;
            last_separator = None;
            while self.ascii(0) == Some(b'_') {
                last_separator = Some(self.position);
                self.position += 1;
            }
        }
        if let Some(position) = last_separator {
            self.report(DiagnosticKind::IllegalUnderscore, position, position + 1);
        }
        seen
    }

    fn exponent(&mut self, start: usize, spelling: &mut String) -> bool {
        self.numeric_ascii(spelling);
        self.illegal_underscores();
        if matches!(self.ascii(0), Some(b'+' | b'-')) {
            self.numeric_ascii(spelling);
            self.illegal_underscores();
        }
        if !self.digits(10, spelling) {
            self.report(DiagnosticKind::MalformedFloatingPoint, start, self.position);
            return false;
        }
        true
    }

    fn illegal_underscores(&mut self) {
        if self.ascii(0) == Some(b'_') {
            let start = self.position;
            while self.ascii(0) == Some(b'_') {
                self.position += 1;
            }
            self.report(DiagnosticKind::IllegalUnderscore, start, start + 1);
        }
    }

    fn numeric_ascii(&mut self, spelling: &mut String) {
        spelling.push(char::from(self.ascii(0).expect("ASCII numeric symbol")));
        self.position += 1;
    }

    fn float_suffix(&mut self, spelling: &mut String) -> NumberKind {
        match self.ascii(0) {
            Some(b'f' | b'F') => {
                self.numeric_ascii(spelling);
                NumberKind::Float
            }
            Some(b'd' | b'D') => {
                self.numeric_ascii(spelling);
                NumberKind::Double
            }
            _ => NumberKind::Double,
        }
    }
}
