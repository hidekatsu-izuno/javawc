//! Stream fastxml events into the owning Java SAX reader.

mod namespace;
mod scope;
mod validation;

use std::{cell::RefCell, io};

use fastxml::Parser;
use javawc::wasm::archive_runtime::{Import, MODULE, sax as abi};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, EqRef, Func, Linker, OwnedRooted, Result, RootScope, Rooted,
    StructRef, TypedFunc, Val, error::Context,
};

use super::{
    GuestArray, char_array, string,
    xml_input::{self, Input, Mode, ReadGuest},
};
use crate::runtime_cli::archive::object::{Payload, PayloadAllocator};

type GuestRef = Option<Rooted<EqRef>>;
type EventGuest = TypedFunc<(GuestRef, i32, GuestRef, i32, i32), GuestRef>;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    namespace::link(linker)?;
    linker.func_wrap(MODULE, Import::SaxParse.name(), parse::<T>)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn parse<T: 'static>(
    mut caller: Caller<'_, T>,
    context: Rooted<StructRef>,
    read: Option<Func>,
    event: Option<Func>,
    scratch: GuestArray,
    chars: GuestArray,
    text: Rooted<StructRef>,
    items: GuestArray,
    encoding: Option<GuestArray>,
    flags: i32,
) -> Result<GuestRef> {
    let label = encoding
        .map(|array| string(&mut caller, &array))
        .transpose()?;
    let read = read
        .ok_or_else(|| wasmtime::Error::msg("missing SAX input callback"))?
        .typed(&caller)?;
    let event = event
        .ok_or_else(|| wasmtime::Error::msg("missing SAX event callback"))?
        .typed(&caller)?;
    let reader = context
        .payload_field(&mut caller, abi::READER_SLOT)?
        .anyref()
        .flatten()
        .context("missing SAX reader")?
        .as_struct(&caller)?
        .context("invalid SAX reader")?;
    let bridge = RefCell::new(Bridge {
        caller,
        context,
        reader,
        scratch,
        chars,
        text,
        items,
        read,
        event,
        failure: None,
    });
    let mut cursor = scope::Events::new(flags);
    let validation = flags & abi::VALIDATION != 0;
    let prolog = RefCell::new(validation::Prolog::default());
    let mut validator = validation.then(validation::Validator::default);

    let result = (|| {
        bridge.borrow_mut().send(abi::START_DOCUMENT, &[], 1, 1)?;
        let characters = flags & abi::CHARACTERS != 0;
        let input = Input::new(Mode::Sax, characters, label.as_deref(), || {
            bridge.borrow_mut().read_chunk(characters)
        })
        .inspect_err(|error| {
            let event = if error.kind() == io::ErrorKind::Unsupported {
                abi::UNSUPPORTED_ENCODING
            } else if flags & abi::LEGACY_BYTE_ERRORS != 0
                && error
                    .get_ref()
                    .is_some_and(|e| e.is::<xml_input::MalformedBytes>())
            {
                abi::MALFORMED_BYTES
            } else {
                return;
            };
            let _ = bridge.borrow_mut().send(event, &[error.to_string()], 0, 0);
        })?;
        if !characters {
            bridge.borrow_mut().send(
                abi::LOCATOR_ENCODING,
                &[input.encoding().to_owned()],
                0,
                0,
            )?;
        }
        let input = validation::Observe {
            input,
            prolog: validation.then_some(&prolog),
        };
        Parser::from_reader(io::BufReader::new(input)).for_each_event(|event| {
            let mut send = |kind, values: &[String], line, column| {
                bridge.borrow_mut().send(kind, values, line, column)
            };
            let validity = if let Some(validator) = &mut validator {
                validator.accept(event, &prolog, &mut send)?
            } else {
                validation::Event::Unchanged
            };
            cursor.accept(event, validity, || bridge.borrow_mut().options(), send)
        })
    })();

    let mut bridge = bridge.into_inner();
    if let Err(error) = result
        && bridge.failure.is_none()
    {
        let _ = bridge.send(abi::FATAL, &[error.to_string()], 0, 0);
    }
    match bridge.failure {
        Some(Failure::Java(exception)) => Ok(Some(exception.to_rooted(&mut bridge.caller))),
        Some(Failure::Host(error)) => Err(error),
        None => Ok(None),
    }
}

enum Failure {
    Java(OwnedRooted<EqRef>),
    Host(wasmtime::Error),
}

struct Bridge<'a, T: 'static> {
    caller: Caller<'a, T>,
    context: Rooted<StructRef>,
    reader: Rooted<StructRef>,
    scratch: GuestArray,
    chars: GuestArray,
    text: Rooted<StructRef>,
    items: GuestArray,
    read: ReadGuest,
    event: EventGuest,
    failure: Option<Failure>,
}

impl<T: 'static> Bridge<'_, T> {
    fn read_chunk(&mut self, characters: bool) -> io::Result<Vec<u8>> {
        match xml_input::read_guest(
            &mut self.caller,
            self.context,
            &self.read,
            self.scratch,
            characters,
        ) {
            Ok((None, bytes)) => Ok(bytes),
            Ok((Some(failure), _)) => {
                self.failure = Some(Failure::Java(failure));
                Err(io::Error::other("SAX input read failed"))
            }
            Err(error) => {
                self.failure = Some(Failure::Host(error));
                Err(io::Error::other("SAX input read failed"))
            }
        }
    }

    fn options(&mut self) -> io::Result<i32> {
        match self.reader.payload_field(&mut self.caller, abi::OPTIONS) {
            Ok(value) => Ok(value.unwrap_i32()),
            Err(error) => {
                self.failure = Some(Failure::Host(error));
                Err(io::Error::other("Could not read SAX features"))
            }
        }
    }

    fn send(&mut self, kind: i32, values: &[String], line: i32, column: i32) -> io::Result<()> {
        let result = self.send_event(kind, values, line, column);
        self.finish(result)
    }

    fn finish(&mut self, result: Result<Option<OwnedRooted<EqRef>>>) -> io::Result<()> {
        let failure = match result {
            Ok(None) => return Ok(()),
            Ok(Some(exception)) => Failure::Java(exception),
            Err(error) => Failure::Host(error),
        };
        self.failure = Some(failure);
        Err(io::Error::other("SAX callback failed"))
    }

    fn send_event(
        &mut self,
        kind: i32,
        values: &[String],
        line: i32,
        column: i32,
    ) -> Result<Option<OwnedRooted<EqRef>>> {
        let mut scope = RootScope::new(&mut self.caller);
        let ty = self.text.ty(&scope)?;
        let allocator = PayloadAllocator::new(&mut scope, ty);
        let mut entries = Vec::with_capacity(values.len());
        for value in values {
            // An omitted declaration field is null in ContentHandler.declaration.
            if kind == abi::XML_DECLARATION && value.is_empty() {
                entries.push(Val::AnyRef(None));
                continue;
            }
            let array = char_array(&mut scope, &self.chars, value.encode_utf16())?;
            let string = PayloadAllocator::allocate(
                &mut scope,
                &allocator,
                &[Val::AnyRef(Some(array.into()))],
            )?;
            entries.push(Val::AnyRef(Some(string.into())));
        }
        let ty = self.items.ty(&scope)?;
        let array = ArrayRefPre::new(&mut scope, ty);
        let array = ArrayRef::new_fixed(&mut scope, &array, &entries)?;
        let exception = self.event.call(
            &mut scope,
            (
                Some(self.context.to_eqref()),
                kind,
                Some(array.to_eqref()),
                line,
                column,
            ),
        )?;
        exception
            .map(|error| error.to_owned_rooted(&mut scope))
            .transpose()
    }
}
