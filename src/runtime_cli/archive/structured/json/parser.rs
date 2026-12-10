//! Pull-driven JSON-P parsing over incremental Java stream reads.

mod lexer;
mod model;
mod tree;

use std::sync::Mutex;

use javawc::wasm::archive_runtime::{Import, MODULE, document as doc, json_parser as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, bail, ensure};

use super::{GuestArray, Handle, Json, Node, data, number, stored, string};
use crate::runtime_cli::{archive::http::char_array, http_io::GuestBytes};

use lexer::{Kind, Lexer, Position, Step, Token};

#[derive(Clone, Copy, Eq, PartialEq)]
enum Context {
    ArrayFirst,
    ArrayValue,
    ArrayDelimiter,
    ObjectFirst,
    ObjectName,
    ObjectColon,
    ObjectValue,
    ObjectDelimiter,
}

impl Context {
    fn array(self) -> bool {
        matches!(
            self,
            Self::ArrayFirst | Self::ArrayValue | Self::ArrayDelimiter
        )
    }
}

struct Frame {
    context: Context,
    origin: i64,
}

enum Input {
    Characters,
    Bytes(bytes::Input),
    Model(model::Cursor),
}

struct Parser {
    lexer: Lexer,
    input: Input,
    frames: Vec<Frame>,
    root: bool,
    current: i32,
    text: Vec<u16>,
    problem: Option<Position>,
    duplicate: Option<String>,
    key_strategy: i32,
    skip: Option<usize>,
    tree: Option<tree::Tree>,
}

impl Parser {
    fn new(characters: bool) -> Self {
        let input = if characters {
            Input::Characters
        } else {
            Input::Bytes(bytes::Input::default())
        };
        Self {
            lexer: Lexer::default(),
            input,
            frames: Vec::new(),
            root: false,
            current: abi::NONE,
            text: Vec::new(),
            problem: None,
            duplicate: None,
            key_strategy: abi::KEY_LAST,
            skip: None,
            tree: None,
        }
    }

    fn error(&mut self, position: Position) -> i32 {
        self.problem = Some(position);
        abi::BAD_JSON
    }

    fn has_next(&mut self) -> i32 {
        if self.problem.is_some() {
            return abi::BAD_JSON;
        }
        if !self.root || !self.frames.is_empty() {
            return abi::READY;
        }
        match self.lexer.token() {
            Step::More => abi::NEED_INPUT,
            Step::End => abi::NONE,
            Step::Token(_) => self.error(self.lexer.last()),
            Step::Invalid(position) => self.error(position),
        }
    }

    fn next(&mut self) -> i32 {
        self.advance(false)
    }

    fn next_root(&mut self) -> i32 {
        if !self.frames.is_empty() {
            return abi::WRONG_STATE;
        }
        self.advance(true)
    }

    fn advance(&mut self, sequence: bool) -> i32 {
        if self.problem.is_some() {
            return abi::BAD_JSON;
        }
        if !sequence {
            match self.has_next() {
                abi::READY => {}
                result => return result,
            }
        }
        loop {
            let token = match self.lexer.token() {
                Step::Token(token) => token,
                Step::More => return abi::NEED_INPUT,
                Step::End if sequence && self.frames.is_empty() => return abi::NONE,
                Step::End => return self.error(self.lexer.position()),
                Step::Invalid(position) => return self.error(position),
            };
            let context = self.frames.last_mut().map(|frame| &mut frame.context);
            let event = match (context, token.kind) {
                (Some(context @ Context::ArrayDelimiter), Kind::Comma) => {
                    *context = Context::ArrayValue;
                    continue;
                }
                (Some(context @ Context::ObjectDelimiter), Kind::Comma) => {
                    *context = Context::ObjectName;
                    continue;
                }
                (Some(context @ Context::ObjectColon), Kind::Colon) => {
                    *context = Context::ObjectValue;
                    continue;
                }
                (Some(context @ (Context::ObjectFirst | Context::ObjectName)), Kind::String) => {
                    *context = Context::ObjectColon;
                    abi::KEY_NAME
                }
                (Some(Context::ArrayFirst | Context::ArrayDelimiter), Kind::EndArray) => {
                    self.frames.pop();
                    abi::END_ARRAY
                }
                (Some(Context::ObjectFirst | Context::ObjectDelimiter), Kind::EndObject) => {
                    self.frames.pop();
                    abi::END_OBJECT
                }
                (
                    None | Some(Context::ArrayFirst | Context::ArrayValue | Context::ObjectValue),
                    _,
                ) => match self.value(&token) {
                    Some(event) => event,
                    None => return self.error(self.lexer.last()),
                },
                _ => return self.error(self.lexer.last()),
            };
            self.current = event;
            self.text = token.text;
            return event;
        }
    }

    fn value(&mut self, token: &Token) -> Option<i32> {
        let event = match token.kind {
            Kind::Array => abi::START_ARRAY,
            Kind::Object => abi::START_OBJECT,
            Kind::String => abi::VALUE_STRING,
            Kind::Number => abi::VALUE_NUMBER,
            Kind::True => abi::VALUE_TRUE,
            Kind::False => abi::VALUE_FALSE,
            Kind::Null => abi::VALUE_NULL,
            _ => return None,
        };
        if let Some(context) = self.frames.last_mut() {
            context.context = if context.context.array() {
                Context::ArrayDelimiter
            } else {
                Context::ObjectDelimiter
            };
        } else {
            self.root = true;
        }
        match token.kind {
            Kind::Array | Kind::Object => {
                let context = if token.kind == Kind::Array {
                    Context::ArrayFirst
                } else {
                    Context::ObjectFirst
                };
                self.frames.push(Frame {
                    context,
                    origin: self.lexer.last().offset,
                });
            }
            _ => {}
        }
        Some(event)
    }

    fn skip(&mut self, array: bool) -> i32 {
        let depth = match self.skip {
            Some(depth) => depth,
            None => {
                if !self
                    .frames
                    .last()
                    .is_some_and(|frame| frame.context.array() == array)
                {
                    return abi::NONE;
                }
                let depth = self.frames.len();
                self.skip = Some(depth);
                depth
            }
        };
        while self.frames.len() >= depth {
            let result = self.next();
            if result <= abi::NONE {
                return result;
            }
        }
        self.skip = None;
        abi::NONE
    }

    fn location(&self, failure: bool) -> Position {
        if failure {
            self.problem.unwrap_or_else(|| self.lexer.position())
        } else {
            self.lexer.position()
        }
    }

    fn context(&self) -> (i32, i64) {
        self.frames.last().map_or((abi::ANY_VALUE, -1), |frame| {
            let kind = if frame.context.array() {
                abi::START_ARRAY
            } else {
                abi::START_OBJECT
            };
            (kind, frame.origin)
        })
    }

    fn duplicate_key(&mut self, key: String) -> i32 {
        self.duplicate = Some(key);
        self.error(self.lexer.last())
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::JsonParserOpen.name(),
        |mut caller: Caller<'_, T>, characters: i32| {
            ExternRef::new(&mut caller, Mutex::new(Parser::new(characters != 0)))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserModel.name(),
        |mut caller: Caller<'_, T>, value: Option<Handle>, source: Option<GuestArray>| {
            let value = match value {
                Some(value) => stored(&caller, &value)?.clone(),
                None => {
                    let Some(source) = source else {
                        bail!("missing JSON parser model source");
                    };
                    let text = string(&mut caller, &source)?;
                    Json::Parsed(sonic_rs::from_str(&text)?)
                }
            };
            ensure!(
                matches!(value.kind(), doc::ARRAY | doc::OBJECT),
                "invalid JSON parser model"
            );
            let mut parser = Parser::new(true);
            parser.input = Input::Model(model::Cursor::new(value));
            ExternRef::new(&mut caller, Mutex::new(parser))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserModelNext.name(),
        |mut caller: Caller<'_, T>, state: Handle, cells: Option<GuestArray>| {
            let mut next = {
                let mut parser = data::<Mutex<Parser>, _>(&caller, &state)?
                    .lock()
                    .expect("JSON parser");
                let Input::Model(model) = &mut parser.input else {
                    bail!("expected a JSON object model parser");
                };
                model.pull()
            };
            // Resolve carried values without holding a borrow on the Wasmtime caller.
            let original = next.resolve(&mut caller, cells)?;
            let mut parser = data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser");
            let Input::Model(model) = &mut parser.input else {
                bail!("expected a JSON object model parser");
            };
            let (event, text) = model.finish(next)?;
            if event != abi::NONE {
                parser.current = event;
                parser.text = text;
            }
            Ok((event, original))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserFeed.name(),
        |mut caller: Caller<'_, T>, state: Handle, array: GuestArray, count: i32| {
            let characters = matches!(
                data::<Mutex<Parser>, _>(&caller, &state)?
                    .lock()
                    .expect("JSON parser")
                    .input,
                Input::Characters
            );
            let mut chars = Vec::new();
            let mut bytes = Vec::new();
            if count >= 0 {
                if characters {
                    let length = u32::try_from(count)?;
                    ensure!(
                        length <= array.len(&caller)?,
                        "invalid JSON parser input length"
                    );
                    for index in 0..length {
                        chars.push(array.get(&mut caller, index)?.unwrap_i32() as u16);
                    }
                } else {
                    let read = GuestBytes::new(&caller, &array, 0, count)?;
                    bytes.resize(read.len(), 0);
                    read.copy_to(&mut caller, 0, &mut bytes)?;
                }
            }
            let mut parser = data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser");
            let Parser { lexer, input, .. } = &mut *parser;
            ensure!(!lexer.eof, "JSON parser already received end of input");
            lexer.compact();
            lexer.eof = count < 0;
            match input {
                Input::Characters => lexer.input.extend(chars),
                Input::Bytes(input) => input.feed(&bytes, lexer.eof, &mut lexer.input),
                Input::Model(_) => bail!("cannot feed an object model parser"),
            };
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserStep.name(),
        |caller: Caller<'_, T>, state: Handle, operation: i32| {
            let mut parser = data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser");
            if let Input::Model(model) = &mut parser.input {
                return Ok(match operation {
                    abi::HAS_NEXT => i32::from(model.has_next()),
                    abi::CURRENT => parser.current,
                    abi::NEXT => {
                        let next = model.pull();
                        let (event, text) = model.finish(next)?;
                        if event != abi::NONE {
                            parser.current = event;
                            parser.text = text;
                        }
                        event
                    }
                    abi::SKIP_ARRAY | abi::SKIP_OBJECT => {
                        if let Some(event) = model.skip(operation == abi::SKIP_ARRAY) {
                            parser.current = event;
                            parser.text.clear();
                        }
                        abi::NONE
                    }
                    _ => bail!("invalid JSON object model parser operation"),
                });
            }
            Ok(match operation {
                abi::HAS_NEXT => parser.has_next(),
                abi::NEXT => parser.next(),
                abi::NEXT_ROOT => parser.next_root(),
                abi::CURRENT => parser.current,
                abi::SKIP_ARRAY | abi::SKIP_OBJECT => parser.skip(operation == abi::SKIP_ARRAY),
                abi::CLOSE => {
                    parser.lexer.release();
                    parser.input = Input::Characters;
                    parser.skip = None;
                    parser.tree = None;
                    abi::NONE
                }
                _ => bail!("invalid JSON parser operation"),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserText.name(),
        |mut caller: Caller<'_, T>, state: Handle, numeric: i32, template: GuestArray| {
            let value = {
                let parser = data::<Mutex<Parser>, _>(&caller, &state)?
                    .lock()
                    .expect("JSON parser");
                if numeric == abi::ERROR_TEXT {
                    parser.duplicate.as_ref().map(|key| {
                        format!("Duplicate key '{key}' is not allowed")
                            .encode_utf16()
                            .collect()
                    })
                } else {
                    match parser.current {
                        abi::VALUE_NUMBER => Some(parser.text.clone()),
                        abi::VALUE_STRING | abi::KEY_NAME if numeric == 0 => {
                            Some(parser.text.clone())
                        }
                        _ => None,
                    }
                }
            };
            value
                .map(|value| char_array(&mut caller, &template, value))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserNumber.name(),
        |caller: Caller<'_, T>, state: Handle, integral: i32| {
            let parser = data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser");
            if parser.current != abi::VALUE_NUMBER {
                return Ok((0, 0i64));
            }
            let value = String::from_utf16(&parser.text)?;
            let result = if integral != 0 {
                i64::from(number::is_integral(&value))
            } else {
                number::convert(&value, doc::LONG_VALUE).expect("JSON numeric token")
            };
            Ok((1, result))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserLocation.name(),
        |caller: Caller<'_, T>, state: Handle, failure: i32| {
            let parser = data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser");
            if matches!(parser.input, Input::Model(_)) {
                return Ok((-1, -1, -1));
            }
            let location = if failure == abi::LAST_LOCATION {
                parser.lexer.last()
            } else {
                parser.location(failure != 0)
            };
            Ok((location.line, location.column, location.offset))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserValue.name(),
        |mut caller: Caller<'_, T>, state: Handle, requested: i32| {
            let result = data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser")
                .materialize(requested);
            Ok(match result {
                Ok(value) => (
                    abi::READY,
                    value.kind(),
                    Some(ExternRef::new(&mut caller, Node::Json(value))?),
                ),
                Err(status) => (status, 0, None),
            })
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserContext.name(),
        |caller: Caller<'_, T>, state: Handle| {
            Ok(data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser")
                .context())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonParserKeyStrategy.name(),
        |caller: Caller<'_, T>, state: Handle, strategy: i32| {
            ensure!(
                matches!(strategy, abi::KEY_LAST | abi::KEY_FIRST | abi::KEY_NONE),
                "invalid JSON reader key strategy"
            );
            data::<Mutex<Parser>, _>(&caller, &state)?
                .lock()
                .expect("JSON parser")
                .key_strategy = strategy;
            Ok(())
        },
    )?;
    Ok(())
}

mod bytes {
    use encoding_rs::{CoderResult, UTF_8, UTF_16BE, UTF_16LE};

    #[derive(Default)]
    pub(super) struct Input {
        pending: Vec<u8>,
        decoder: Option<Codec>,
    }

    enum Codec {
        Common(Box<encoding_rs::Decoder>),
        Utf32(bool),
    }

    impl Input {
        pub fn feed(&mut self, bytes: &[u8], eof: bool, target: &mut Vec<u16>) {
            self.pending.extend_from_slice(bytes);
            if self.decoder.is_none() {
                if self.pending.len() < 4 && !eof {
                    return;
                }
                let (codec, mark) = match self.pending.as_slice() {
                    [0, 0, 0xfe, 0xff, ..] => (Codec::Utf32(false), 4),
                    [0xff, 0xfe, 0, 0, ..] => (Codec::Utf32(true), 4),
                    [0xef, 0xbb, 0xbf, ..] => (common(UTF_8), 3),
                    [0xfe, 0xff, ..] => (common(UTF_16BE), 2),
                    [0xff, 0xfe, ..] => (common(UTF_16LE), 2),
                    [0, 0, 0, _, ..] => (Codec::Utf32(false), 0),
                    [_, 0, 0, 0, ..] => (Codec::Utf32(true), 0),
                    [0, _, 0, _, ..] => (common(UTF_16BE), 0),
                    [_, 0, _, 0, ..] => (common(UTF_16LE), 0),
                    _ => (common(UTF_8), 0),
                };
                self.decoder = Some(codec);
                self.pending.drain(..mark);
            }
            match self.decoder.as_mut().expect("JSON byte decoder") {
                Codec::Common(decoder) => {
                    let mut output = [0; 2048];
                    let mut input = self.pending.as_slice();
                    loop {
                        let (result, read, written, _) =
                            decoder.decode_to_utf16(input, &mut output, eof);
                        target.extend_from_slice(&output[..written]);
                        input = &input[read..];
                        if result == CoderResult::InputEmpty {
                            break;
                        }
                    }
                    self.pending.clear();
                }
                Codec::Utf32(little_endian) => {
                    let mut output = [0; 2];
                    let mut chunks = self.pending.chunks_exact(4);
                    for chunk in &mut chunks {
                        let bytes: [u8; 4] = chunk.try_into().expect("fixed UTF-32 unit");
                        let unit = if *little_endian {
                            u32::from_le_bytes(bytes)
                        } else {
                            u32::from_be_bytes(bytes)
                        };
                        let decoded = char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER);
                        target.extend_from_slice(decoded.encode_utf16(&mut output));
                    }
                    let remainder = chunks.remainder().len();
                    let consumed = self.pending.len() - remainder;
                    self.pending.drain(..consumed);
                    if eof && remainder != 0 {
                        target.push(0xfffd);
                        self.pending.clear();
                    }
                }
            }
        }
    }

    fn common(encoding: &'static encoding_rs::Encoding) -> Codec {
        Codec::Common(Box::new(encoding.new_decoder_without_bom_handling()))
    }
}
