//! Argument-file and environment tokenization for OpenJDK's tool launcher.

use unjw::wasm::archive_runtime::{self as abi, Import, command_line as protocol};
use wasmtime::{ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val};
use wasmtime_wasi::p2::bindings::filesystem::types::ErrorCode;

use super::{
    Runtime,
    filesystem::read_bytes,
    http::{char_array, units},
    object::PayloadAllocator,
};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::CommandLineTokens.name(),
        |mut caller: Caller<'_, T>,
         input: Rooted<ArrayRef>,
         array: Rooted<ArrayRef>,
         string: Rooted<StructRef>| {
            let text = units(&mut caller, &input)?;
            environment_tokens(&text)
                .map(|tokens| strings(&mut caller, input, array, string, tokens))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ReadCommandArguments.name(),
        move |mut caller: Caller<'_, T>,
              path: Rooted<ArrayRef>,
              release: i32,
              array: Rooted<ArrayRef>,
              string: Rooted<StructRef>| {
            let name = units(&mut caller, &path)?;
            let bytes = match read_bytes(runtime(caller.data_mut()), &name, release) {
                Ok(bytes) => bytes,
                Err(error) => {
                    let status = match error {
                        ErrorCode::NoEntry | ErrorCode::NotDirectory => protocol::FILE_MISSING,
                        ErrorCode::Access | ErrorCode::NotPermitted => protocol::FILE_DENIED,
                        ErrorCode::IsDirectory => protocol::FILE_DIRECTORY,
                        _ => protocol::FILE_IO,
                    };
                    return Ok((status, None));
                }
            };
            let text = match std::str::from_utf8(&bytes) {
                Ok(text) => text,
                Err(error) => {
                    let length = error
                        .error_len()
                        .unwrap_or(bytes.len() - error.valid_up_to());
                    return Ok((-(length as i32), None));
                }
            };
            let tokens = file_tokens(text.encode_utf16());
            let result = strings(&mut caller, path, array, string, tokens)?;
            Ok((protocol::FILE_OK, Some(result)))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::CommandLineTokenStep.name(),
        |state: i32, unit: i32| -> Result<(i32, i32, i32)> {
            let state = State::ALL
                .get(state as usize)
                .copied()
                .context("invalid tokenizer state")?;
            let unit = if unit == -1 {
                None
            } else {
                Some(u16::try_from(unit)?)
            };
            let (state, action) = step(state, unit);
            let (action, value) = match action {
                Action::Read => (protocol::READ, 0),
                Action::Append(value) => (protocol::APPEND, i32::from(value)),
                Action::EndToken => (protocol::END_TOKEN, 0),
                Action::EndInput => (protocol::END_INPUT, 0),
            };
            Ok((state as i32, action, value))
        },
    )?;
    Ok(())
}

use wasmtime::error::Context;

pub(super) fn strings<T>(
    caller: &mut Caller<'_, T>,
    chars: Rooted<ArrayRef>,
    array: Rooted<ArrayRef>,
    string: Rooted<StructRef>,
    tokens: Vec<Vec<u16>>,
) -> Result<Rooted<ArrayRef>> {
    let string_type = string.ty(&*caller)?;
    let constructor = PayloadAllocator::new(&mut *caller, string_type);
    let mut result = Vec::with_capacity(tokens.len());
    for token in tokens {
        let chars = char_array(&mut *caller, &chars, token)?;
        let string = PayloadAllocator::allocate(
            &mut *caller,
            &constructor,
            &[Val::AnyRef(Some(chars.to_anyref().into()))],
        )?;
        result.push(Val::AnyRef(Some(string.to_anyref().into())));
    }
    let array_type = array.ty(&*caller)?;
    let constructor = ArrayRefPre::new(&mut *caller, array_type);
    ArrayRef::new_fixed(caller, &constructor, &result)
}

const SINGLE: u16 = b'\'' as u16;
const DOUBLE: u16 = b'"' as u16;
const SLASH: u16 = b'\\' as u16;
const COMMENT: u16 = b'#' as u16;
const CR: u16 = 13;
const LF: u16 = 10;

fn whitespace(unit: u16) -> bool {
    matches!(unit, 9 | 10 | 12 | 13 | 32)
}

fn environment_tokens(text: &[u16]) -> Option<Vec<Vec<u16>>> {
    let mut tokens = Vec::new();
    if text.iter().all(|&unit| unit <= 32) {
        return Some(tokens);
    }
    let mut text = text.iter().copied().peekable();
    let mut token = Vec::new();
    let mut quote = None;
    while let Some(unit) = text.next() {
        match (quote, unit) {
            (None, SINGLE | DOUBLE) => quote = Some(unit),
            (Some(delimiter), unit) if unit == delimiter => quote = None,
            (None, unit) if whitespace(unit) => {
                tokens.push(std::mem::take(&mut token));
                while text.next_if(|&unit| whitespace(unit)).is_some() {}
            }
            _ => token.push(unit),
        }
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    quote.is_none().then_some(tokens)
}

#[derive(Clone, Copy)]
enum State {
    Start,
    Comment,
    Unquoted,
    Single,
    Double,
    SingleEscape,
    DoubleEscape,
    SingleContinuation,
    DoubleContinuation,
}

impl State {
    const ALL: [Self; 9] = [
        Self::Start,
        Self::Comment,
        Self::Unquoted,
        Self::Single,
        Self::Double,
        Self::SingleEscape,
        Self::DoubleEscape,
        Self::SingleContinuation,
        Self::DoubleContinuation,
    ];
}

enum Action {
    Read,
    Append(u16),
    EndToken,
    EndInput,
}

fn step(state: State, unit: Option<u16>) -> (State, Action) {
    use Action::*;
    use State::*;
    match (state, unit) {
        (Start | Comment, None) => (Start, EndInput),
        (Start, Some(unit)) if whitespace(unit) => (Start, Read),
        (Start, Some(COMMENT)) => (Comment, Read),
        (Comment, Some(CR | LF)) => (Start, Read),
        (Comment, _) => (Comment, Read),
        (SingleEscape | DoubleEscape, unit) => {
            let single = matches!(state, SingleEscape);
            let quoted = if single { Single } else { Double };
            let continued = if single {
                SingleContinuation
            } else {
                DoubleContinuation
            };
            match unit {
                Some(CR | LF) => (continued, Read),
                Some(unit) => (
                    quoted,
                    Append(match unit {
                        110 => LF,
                        114 => CR,
                        116 => 9,
                        102 => 12,
                        _ => unit,
                    }),
                ),
                None => (quoted, Append(u16::MAX)),
            }
        }
        (SingleContinuation | DoubleContinuation, Some(unit)) if whitespace(unit) => (state, Read),
        (SingleContinuation, _) => step(Single, unit),
        (DoubleContinuation, _) => step(Double, unit),
        (_, None | Some(CR | LF)) => (Start, EndToken),
        (Unquoted, Some(unit)) if whitespace(unit) => (Start, EndToken),
        (Start | Unquoted, Some(SINGLE)) => (Single, Read),
        (Start | Unquoted, Some(DOUBLE)) => (Double, Read),
        (Single, Some(SINGLE)) | (Double, Some(DOUBLE)) => (Unquoted, Read),
        (Single, Some(SLASH)) => (SingleEscape, Read),
        (Double, Some(SLASH)) => (DoubleEscape, Read),
        (Start, Some(unit)) => (Unquoted, Append(unit)),
        (_, Some(unit)) => (state, Append(unit)),
    }
}

fn file_tokens(text: impl IntoIterator<Item = u16>) -> Vec<Vec<u16>> {
    let mut text = text.into_iter();
    let mut unit = text.next();
    let mut state = State::Start;
    let mut tokens = Vec::new();
    let mut token = Vec::new();
    loop {
        let (next, action) = step(state, unit);
        state = next;
        match action {
            Action::Read => unit = text.next(),
            Action::Append(value) => {
                token.push(value);
                unit = text.next();
            }
            Action::EndToken => tokens.push(std::mem::take(&mut token)),
            Action::EndInput => return tokens,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{environment_tokens, file_tokens};

    fn utf16(words: &[&str]) -> Vec<Vec<u16>> {
        words
            .iter()
            .map(|word| word.encode_utf16().collect())
            .collect()
    }

    #[test]
    fn environment_uses_quotes_without_interpreting_backslashes() {
        let input: Vec<_> = r#"  first "two words" 'back\slash' "" "#.encode_utf16().collect();
        assert_eq!(
            environment_tokens(&input),
            Some(utf16(&["", "first", "two words", r"back\slash", ""]))
        );
        assert_eq!(environment_tokens(&utf16(&["'open"]).concat()), None);
    }

    #[test]
    fn argument_file_tokens_keep_escapes_and_at_signs_in_their_context() {
        let input = "# comment\r\nfirst '' \"new\\nline\" \"con\\\n   tinued\" @next word#literal";
        assert_eq!(
            file_tokens(input.encode_utf16()),
            utf16(&[
                "first",
                "",
                "new\nline",
                "continued",
                "@next",
                "word#literal"
            ])
        );
        assert_eq!(file_tokens([0xd800]), vec![vec![0xd800]]);
    }
}
