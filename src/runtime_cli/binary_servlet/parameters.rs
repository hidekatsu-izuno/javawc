//! Lazy request parameter parsing over the active Servlet body stream.

use std::borrow::Cow;

use hyper::{Method, header};
use indexmap::IndexMap;
use javawc::wasm::archive_runtime::{Import, MODULE, servlet_parameters as abi};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, EqRef, Linker, Result, Rooted, StructRef, Val};

use super::{Exchange, GuestArray, Host, active, char_array, multipart, read_all, string};
use crate::runtime_cli::archive::{
    TextEncoding, http::charset_parameter, object::PayloadAllocator,
};

pub(super) const MAX_POST_BYTES: i32 = 2 * 1024 * 1024;
const MAX_PARAMETERS: usize = 1_000;
const FORM: &str = "application/x-www-form-urlencoded";

#[derive(Default)]
pub(super) struct RequestParameters {
    input: Input,
    header_encoding: Option<String>,
    override_encoding: Option<String>,
    default_encoding: Option<Vec<u16>>,
    state: State,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Input {
    #[default]
    Unselected,
    Stream,
    Reader,
}

#[derive(Default)]
enum State {
    #[default]
    Initial,
    Reading,
    Complete(std::result::Result<Parsed, Failure>),
}

#[derive(Clone, Default)]
struct Parsed {
    values: IndexMap<String, Vec<String>>,
    count: usize,
}

#[derive(Clone, Copy)]
enum Failure {
    Invalid,
    Limit,
    Io,
    Reentrant,
}

impl Failure {
    fn status(self) -> i32 {
        match self {
            Self::Invalid => abi::INVALID,
            Self::Limit => abi::LIMIT,
            Self::Io => abi::IO,
            Self::Reentrant => abi::REENTRANT,
        }
    }
}

impl RequestParameters {
    pub(super) fn new(header_encoding: Option<String>, default_encoding: Option<Vec<u16>>) -> Self {
        Self {
            header_encoding,
            default_encoding,
            ..Self::default()
        }
    }

    pub(super) fn encoding_units(&self) -> Option<Vec<u16>> {
        match self.explicit_encoding() {
            Some(label) => Some(label.encode_utf16().collect()),
            None => self.default_encoding.clone(),
        }
    }

    fn explicit_encoding(&self) -> Option<&str> {
        self.override_encoding
            .as_deref()
            .or(self.header_encoding.as_deref())
    }

    pub(super) fn select_input(&mut self, reader: bool) -> i32 {
        if matches!(self.state, State::Reading) {
            return abi::REENTRANT;
        }
        let input = if reader { Input::Reader } else { Input::Stream };
        if self.select(input) {
            abi::OK
        } else {
            abi::BODY_ACCESS_CONFLICT
        }
    }

    pub(super) fn select_multipart(&mut self) -> bool {
        self.select(Input::Stream)
    }

    pub(super) fn has_reader(&self) -> bool {
        self.input == Input::Reader
    }

    fn select(&mut self, input: Input) -> bool {
        if self.input != Input::Unselected && self.input != input {
            return false;
        }
        self.input = input;
        true
    }

    fn set_encoding(&mut self, encoding: Option<String>) -> i32 {
        if self.has_reader() || !matches!(self.state, State::Initial) {
            return abi::OK;
        }
        if encoding
            .as_deref()
            .is_some_and(|name| TextEncoding::open(name).is_none())
        {
            return abi::INVALID;
        }
        self.override_encoding = encoding;
        abi::OK
    }

    pub(super) fn form_encoding(&self) -> TextEncoding {
        self.explicit_encoding()
            .and_then(TextEncoding::open)
            .or_else(|| {
                let label = String::from_utf16(self.default_encoding.as_deref()?).ok()?;
                TextEncoding::open(&label)
            })
            .unwrap_or(TextEncoding::Latin1)
    }

    pub(super) fn multipart_completed(&mut self) {
        if matches!(self.state, State::Complete(Ok(_))) {
            self.state = State::Initial;
        }
    }
}

impl Parsed {
    fn read(&mut self, bytes: &[u8], charset: TextEncoding) -> std::result::Result<(), Failure> {
        for pair in bytes
            .split(|&byte| byte == b'&')
            .filter(|pair| !pair.is_empty())
        {
            let (name, value) = pair
                .iter()
                .position(|&byte| byte == b'=')
                .map_or((pair, &[][..]), |end| (&pair[..end], &pair[end + 1..]));
            if name.is_empty() {
                return Err(Failure::Invalid);
            }
            self.count += 1;
            if self.count > MAX_PARAMETERS {
                return Err(Failure::Limit);
            }
            let name = decode_component(name, charset).ok_or(Failure::Invalid)?;
            let value = decode_component(value, charset).ok_or(Failure::Invalid)?;
            self.values.entry(name).or_default().push(value);
        }
        Ok(())
    }
}

fn decode_component(bytes: &[u8], charset: TextEncoding) -> Option<String> {
    if !bytes.iter().any(|&byte| matches!(byte, b'+' | b'%')) {
        return charset.decode_strict(bytes).map(Cow::into_owned);
    }
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut input = bytes.iter().copied();
    while let Some(byte) = input.next() {
        decoded.push(match byte {
            b'+' => b' ',
            b'%' => {
                ((char::from(input.next()?).to_digit(16)? << 4)
                    | char::from(input.next()?).to_digit(16)?) as u8
            }
            _ => byte,
        });
    }
    charset.decode_strict(&decoded).map(Cow::into_owned)
}

pub(super) fn decode_query(input: &str) -> Option<String> {
    decode_component(input.as_bytes(), TextEncoding::Utf8)
}

fn parse(caller: &mut Caller<'_, Host>, token: i64) -> Result<()> {
    let Some(exchange) = active(caller, token) else {
        return Ok(());
    };
    if !matches!(exchange.parameters_state.state, State::Initial) || exchange.multipart.reading() {
        return Ok(());
    }
    let mut parsed = Parsed::default();
    let query = exchange.original_query().unwrap_or_default();
    if let Err(failure) = parsed.read(query.as_bytes(), TextEncoding::Utf8) {
        exchange.parameters_state.state = State::Complete(Err(failure));
        return Ok(());
    }
    if multipart::is_multipart(exchange)
        && exchange.multipart.configured()
        && (exchange.multipart.parsed() || exchange.parameters_state.input == Input::Unselected)
    {
        exchange.parameters_state.state = State::Reading;
        if let Err(error) = multipart::parse(caller, token) {
            if let Some(exchange) = active(caller, token) {
                exchange.parameters_state.state = State::Initial;
            }
            return Err(error);
        }
        if let Some(exchange) = active(caller, token) {
            let result = exchange
                .multipart
                .parameters()
                .map_err(|error| match error {
                    multipart::Failure::Unconfigured | multipart::Failure::Invalid => {
                        Failure::Invalid
                    }
                    multipart::Failure::Limit => Failure::Limit,
                    multipart::Failure::Io => Failure::Io,
                    multipart::Failure::Reentrant | multipart::Failure::ReaderSelected => {
                        Failure::Reentrant
                    }
                })
                .and_then(|form| {
                    parsed.count += exchange.multipart.count();
                    if parsed.count > MAX_PARAMETERS {
                        return Err(Failure::Limit);
                    }
                    for (name, value) in form {
                        parsed
                            .values
                            .entry(name.clone())
                            .or_default()
                            .push(value.clone());
                    }
                    Ok(parsed)
                });
            exchange.parameters_state.state = State::Complete(result);
        }
        return Ok(());
    }
    if exchange.parameters_state.input != Input::Unselected
        || exchange.method != Method::POST
        || !is_form(exchange)
    {
        exchange.parameters_state.state = State::Complete(Ok(parsed));
        return Ok(());
    }

    let charset = exchange.parameters_state.form_encoding();
    let too_large = exchange
        .request_headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok())
        .is_some_and(|length| length > MAX_POST_BYTES as u64);
    // Reading the body can run guest completion callbacks. Mark the state
    // before releasing the exchange borrow so a callback cannot parse it again.
    exchange.parameters_state.state = State::Reading;
    let result = if too_large {
        Err(Failure::Limit)
    } else {
        match read_all(caller, token, MAX_POST_BYTES + 1)? {
            Some(bytes) if bytes.len() <= MAX_POST_BYTES as usize => {
                parsed.read(&bytes, charset).map(|()| parsed)
            }
            Some(_) => Err(Failure::Limit),
            None => Err(Failure::Io),
        }
    };
    if let Some(exchange) = active(caller, token) {
        exchange.parameters_state.state = State::Complete(result);
    }
    Ok(())
}

pub(super) fn reader_encoding(exchange: &Exchange) -> Vec<u16> {
    exchange
        .parameters_state
        .encoding_units()
        .unwrap_or_else(|| {
            let default = if is_form(exchange) {
                "US-ASCII"
            } else {
                "ISO-8859-1"
            };
            default.encode_utf16().collect()
        })
}

fn is_form(exchange: &Exchange) -> bool {
    exchange
        .request_headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| {
            let media_type = value
                .as_bytes()
                .split(|&byte| byte == b';')
                .next()
                .unwrap_or_default();
            media_type
                .trim_ascii()
                .eq_ignore_ascii_case(FORM.as_bytes())
        })
}

fn effective(exchange: &Exchange) -> std::result::Result<Cow<'_, Parsed>, Failure> {
    let base = match &exchange.parameters_state.state {
        State::Initial | State::Reading => return Err(Failure::Reentrant),
        State::Complete(result) => result.as_ref().map_err(|&failure| failure)?,
    };
    let mut queries = exchange.dispatch_queries().peekable();
    if queries.peek().is_none() {
        return Ok(Cow::Borrowed(base));
    }
    let mut merged = Parsed::default();
    for query in queries {
        merged.read(query.as_bytes(), TextEncoding::Utf8)?;
    }
    if merged.count + base.count > MAX_PARAMETERS {
        return Err(Failure::Limit);
    }
    for (name, values) in &base.values {
        merged
            .values
            .entry(name.clone())
            .or_default()
            .extend(values.iter().cloned());
    }
    merged.count += base.count;
    Ok(Cow::Owned(merged))
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    for (import, response) in [
        (Import::ServletSetContextRequestEncoding, false),
        (Import::ServletSetContextResponseEncoding, true),
    ] {
        linker.func_wrap(
            MODULE,
            import.name(),
            move |mut caller: Caller<'_, Host>, encoding: Option<GuestArray>| -> Result<i32> {
                if !caller.data().starting {
                    return Ok(1);
                }
                let encoding = guest_units(&mut caller, encoding)?;
                let defaults = &mut caller.data_mut().default_encodings;
                if response {
                    defaults.response = encoding;
                } else {
                    defaults.request = encoding;
                }
                Ok(0)
            },
        )?;
    }
    linker.func_wrap(
        MODULE,
        Import::ServletSetRequestEncoding.name(),
        |mut caller: Caller<'_, Host>, token: i64, encoding: Option<GuestArray>| {
            let encoding = encoding
                .map(|chars| string(&mut caller, &chars))
                .transpose()?;
            Ok(active(&mut caller, token).map_or(abi::OK, |exchange| {
                if exchange.multipart.started() {
                    abi::OK
                } else {
                    exchange.parameters_state.set_encoding(encoding)
                }
            }))
        },
    )?;
    linker.func_wrap(MODULE, Import::ServletParameters.name(), parameters)?;
    Ok(())
}

pub(super) fn guest_units(
    caller: &mut Caller<'_, Host>,
    array: Option<GuestArray>,
) -> Result<Option<Vec<u16>>> {
    array
        .map(|array| {
            Ok(array
                .elems(caller)?
                .map(|unit| unit.unwrap_i32() as u16)
                .collect())
        })
        .transpose()
}

fn parameters(
    mut caller: Caller<'_, Host>,
    token: i64,
    mode: i32,
    name: Option<GuestArray>,
    pairs: GuestArray,
    values: GuestArray,
    text: Rooted<StructRef>,
    chars: GuestArray,
) -> Result<(i32, Option<Rooted<EqRef>>)> {
    let name = name.map(|chars| string(&mut caller, &chars)).transpose()?;
    parse(&mut caller, token)?;
    let selection = match active(&mut caller, token)
        .map(|exchange| effective(exchange))
        .transpose()
    {
        Ok(Some(parsed)) => match mode {
            abi::FIRST => Selection::First(
                name.as_ref()
                    .and_then(|name| parsed.values.get(name))
                    .and_then(|values| values.first())
                    .cloned(),
            ),
            abi::VALUES => Selection::List(
                name.as_ref()
                    .and_then(|name| parsed.values.get(name))
                    .cloned(),
            ),
            abi::NAMES => Selection::List(Some(parsed.values.keys().cloned().collect())),
            abi::MAP => Selection::Map(parsed.into_owned().values),
            _ => wasmtime::bail!("unknown Servlet parameter operation {mode}"),
        },
        Ok(None) => match mode {
            abi::NAMES => Selection::List(Some(Vec::new())),
            abi::MAP => Selection::Map(IndexMap::new()),
            _ => return Ok((abi::OK, None)),
        },
        Err(failure) => return Ok((failure.status(), None)),
    };
    let text_type = text.ty(&caller)?;
    let values_type = values.ty(&caller)?;
    let allocator = PayloadAllocator::new(&mut caller, text_type);
    let string_array = ArrayRefPre::new(&mut caller, values_type);
    let result = match selection {
        Selection::First(value) => value
            .map(|value| text_value(&mut caller, &allocator, &chars, &value))
            .transpose()?
            .map(|text| text.to_eqref()),
        Selection::List(values) => values
            .map(|values| text_values(&mut caller, &allocator, &string_array, &chars, &values))
            .transpose()?
            .map(|array| array.to_eqref()),
        Selection::Map(selected) => {
            let mut entries = Vec::with_capacity(selected.len() * 2);
            for (name, values) in selected {
                let name = text_value(&mut caller, &allocator, &chars, &name)?;
                let values = text_values(&mut caller, &allocator, &string_array, &chars, &values)?;
                entries.extend([
                    Val::AnyRef(Some(name.into())),
                    Val::AnyRef(Some(values.into())),
                ]);
            }
            let ty = pairs.ty(&caller)?;
            let pairs = ArrayRefPre::new(&mut caller, ty);
            Some(ArrayRef::new_fixed(&mut caller, &pairs, &entries)?.to_eqref())
        }
    };
    Ok((abi::OK, result))
}

enum Selection {
    First(Option<String>),
    List(Option<Vec<String>>),
    Map(IndexMap<String, Vec<String>>),
}

pub(super) fn text_value(
    caller: &mut Caller<'_, Host>,
    allocator: &PayloadAllocator,
    chars: &GuestArray,
    text: &str,
) -> Result<Rooted<StructRef>> {
    let chars = char_array(caller, chars, text.encode_utf16())?;
    PayloadAllocator::allocate(caller, allocator, &[Val::AnyRef(Some(chars.into()))])
}

pub(super) fn text_values(
    caller: &mut Caller<'_, Host>,
    allocator: &PayloadAllocator,
    array: &ArrayRefPre,
    chars: &GuestArray,
    values: &[String],
) -> Result<GuestArray> {
    let entries = values
        .iter()
        .map(|value| {
            text_value(caller, allocator, chars, value).map(|text| Val::AnyRef(Some(text.into())))
        })
        .collect::<Result<Vec<_>>>()?;
    ArrayRef::new_fixed(caller, array, &entries)
}

pub(super) fn request_encoding(headers: &hyper::HeaderMap) -> Option<String> {
    let content_type = headers.get(header::CONTENT_TYPE)?;
    let value = content_type
        .to_str()
        .map(Cow::Borrowed)
        .unwrap_or_else(|_| {
            Cow::Owned(
                content_type
                    .as_bytes()
                    .iter()
                    .copied()
                    .map(char::from)
                    .collect(),
            )
        });
    charset_parameter(&value).map(str::to_owned)
}
