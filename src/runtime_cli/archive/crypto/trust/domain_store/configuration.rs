//! Domain keystore configuration grammar.

use std::{collections::BTreeMap, iter::Peekable, str::Chars};

type Properties = BTreeMap<String, String>;

pub(super) struct Configuration {
    pub separator: Option<String>,
    pub stores: BTreeMap<String, Properties>,
}

pub(super) fn parse(
    text: &str,
    fragment: Option<&str>,
    expand: impl Fn(&str) -> Option<String>,
) -> Result<Option<Configuration>, String> {
    let mut fields = Fields {
        input: text.chars().peekable(),
        line: 1,
    };
    let mut domains = BTreeMap::new();
    while let Some(token) = fields.next()? {
        if matches!(token, Token::Symbol(';')) {
            continue;
        }
        fields.keyword(token, "domain")?;
        let name = fields.word("domain name")?;
        let properties = fields.properties('{', &expand)?;
        let mut stores = BTreeMap::new();
        loop {
            let token = fields.required("keystore or '}'")?;
            if matches!(token, Token::Symbol('}')) {
                break;
            }
            fields.keyword(token, "keystore")?;
            let store = fields.word("keystore name")?;
            let mut inherited = properties.clone();
            inherited.extend(fields.properties(';', &expand)?);
            if stores.insert(store.clone(), inherited).is_some() {
                return Err(format!("duplicate keystore name: {store}"));
            }
        }
        if !matches!(fields.required("';'")?, Token::Symbol(';')) {
            return Err(fields.expected("';'"));
        }
        let configuration = Configuration {
            separator: properties.get("entrynameseparator").cloned(),
            stores,
        };
        if domains.insert(name.clone(), configuration).is_some() {
            return Err(format!("duplicate keystore domain name: {name}"));
        }
    }
    Ok(domains.into_iter().find_map(|(name, configuration)| {
        fragment
            .is_none_or(|fragment| name.eq_ignore_ascii_case(fragment))
            .then_some(configuration)
    }))
}

enum Token {
    Word(String),
    Quoted(String),
    Symbol(char),
}

struct Fields<'a> {
    input: Peekable<Chars<'a>>,
    line: usize,
}

impl Fields<'_> {
    fn properties(
        &mut self,
        terminator: char,
        expand: &impl Fn(&str) -> Option<String>,
    ) -> Result<Properties, String> {
        let mut result = BTreeMap::new();
        loop {
            let key = match self.required("property name")? {
                Token::Symbol(symbol) if symbol == terminator => return Ok(result),
                Token::Word(key) => key.to_lowercase(),
                _ => return Err(self.expected("property name")),
            };
            if !matches!(self.required("'='")?, Token::Symbol('=')) {
                return Err(self.expected("'='"));
            }
            let Token::Quoted(value) = self.required("quoted property value")? else {
                return Err(self.expected("quoted property value"));
            };
            result.insert(key, expand_properties(&value, expand)?);
        }
    }

    fn keyword(&self, token: Token, expected: &str) -> Result<(), String> {
        match token {
            Token::Word(word) if word.eq_ignore_ascii_case(expected) => Ok(()),
            _ => Err(self.expected(expected)),
        }
    }

    fn word(&mut self, expected: &str) -> Result<String, String> {
        match self.required(expected)? {
            Token::Word(word) => Ok(word),
            _ => Err(self.expected(expected)),
        }
    }

    fn required(&mut self, expected: &str) -> Result<Token, String> {
        self.next()?.ok_or_else(|| self.expected(expected))
    }

    fn expected(&self, text: &str) -> String {
        format!("line {}: expected {text}", self.line)
    }

    fn next(&mut self) -> Result<Option<Token>, String> {
        while let Some(character) = self.input.next() {
            match character {
                '\n' => self.line += 1,
                '\0'..=' ' => {}
                '/' if self.input.next_if_eq(&'/').is_some() => {
                    while self.input.next_if(|value| *value != '\n').is_some() {}
                }
                '/' if self.input.next_if_eq(&'*').is_some() => loop {
                    match self.input.next() {
                        Some('*') if self.input.next_if_eq(&'/').is_some() => break,
                        Some('\n') => self.line += 1,
                        Some(_) => {}
                        None => return Err(self.expected("end of block comment")),
                    }
                },
                '"' => return self.quoted().map(Token::Quoted).map(Some),
                character if word_character(character) => {
                    let mut word = String::from(character);
                    while let Some(next) = self.input.next_if(|&next| word_character(next)) {
                        word.push(next);
                    }
                    return Ok(Some(Token::Word(word)));
                }
                symbol => return Ok(Some(Token::Symbol(symbol))),
            }
        }
        Ok(None)
    }

    fn quoted(&mut self) -> Result<String, String> {
        let mut value = String::new();
        loop {
            match self.input.next() {
                Some('"') => return Ok(value),
                Some('\\') => value.push(self.escaped()?),
                Some('\n' | '\r') | None => return Err(self.expected("end of quoted string")),
                Some(character) => value.push(character),
            }
        }
    }

    fn escaped(&mut self) -> Result<char, String> {
        let character = self.input.next().ok_or_else(|| self.expected("escape"))?;
        Ok(match character {
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0b',
            first @ '0'..='7' => {
                let mut number = first.to_digit(8).unwrap();
                for _ in 0..if first <= '3' { 2 } else { 1 } {
                    let Some(next) = self.input.next_if(|next| next.is_digit(8)) else {
                        break;
                    };
                    number = 8 * number + next.to_digit(8).unwrap();
                }
                char::from_u32(number).unwrap()
            }
            other => other,
        })
    }
}

fn word_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '$' | '\u{a0}'..)
}

fn expand_properties(
    value: &str,
    expand: &impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut rest = value;
    let mut output = String::new();
    while let Some((prefix, expression)) = rest.split_once("${") {
        output.push_str(prefix);
        if let Some(escaped) = expression.strip_prefix('{') {
            let Some((literal, suffix)) = escaped.split_once("}}") else {
                break;
            };
            output.push_str("${{");
            output.push_str(literal);
            output.push_str("}}");
            rest = suffix;
            continue;
        }
        let Some((name, suffix)) = expression.split_once('}') else {
            break;
        };
        if name == "/" {
            output.push('/');
        } else if let Some(value) = expand(name) {
            output.push_str(&value);
        } else {
            return Err(format!("unable to expand property {name}"));
        }
        rest = suffix;
    }
    output.push_str(rest);
    Ok(output)
}
