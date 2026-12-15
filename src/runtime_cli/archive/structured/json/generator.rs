//! JSON-P generator context and incremental UTF-16 output.

use std::{collections::VecDeque, sync::Mutex};

use javawc::wasm::archive_runtime::{self, Import, MODULE, document as doc, json_generator as abi};
use wasmtime::{Caller, ExternRef, Linker, Result, bail, error::Context};

use super::{GuestArray, Handle, Json, data, stored, string};
use crate::runtime_cli::archive::http::{char_array, units};

const BUFFER_SIZE: usize = 4096;

enum Scope {
    Array,
    Object { pending_key: bool },
}

struct Frame {
    scope: Scope,
    written: bool,
}

#[derive(Default)]
struct Generator {
    output: VecDeque<u16>,
    stack: Vec<Frame>,
    root_written: bool,
    closed: bool,
    pretty: bool,
}

impl Generator {
    fn allows_value(&self, named: bool) -> bool {
        match self.stack.last().map(|frame| &frame.scope) {
            None => !self.root_written && !named,
            Some(Scope::Array) => !named,
            Some(Scope::Object { pending_key }) => named != *pending_key,
        }
    }

    fn named_prefix(&mut self, name: &[u16]) {
        self.separator();
        quote(name, &mut self.output);
        self.output.push_back(u16::from(b':'));
        if self.pretty {
            self.output.push_back(u16::from(b' '));
        }
    }

    fn separator(&mut self) {
        let frame = self.stack.last_mut().expect("nested JSON generator scope");
        if frame.written {
            self.output.push_back(u16::from(b','));
        }
        frame.written = true;
        self.line_break();
    }

    fn line_break(&mut self) {
        if self.pretty {
            indent(self.stack.len(), &mut self.output);
        }
    }

    fn begin_value(&mut self, name: Option<&[u16]>) {
        match self.stack.last_mut().map(|frame| &mut frame.scope) {
            None => self.root_written = true,
            Some(Scope::Array) => self.separator(),
            Some(Scope::Object { pending_key }) => {
                *pending_key = false;
                if let Some(name) = name {
                    self.named_prefix(name);
                }
            }
        }
    }

    fn step(&mut self, operation: i32, name: Option<&[u16]>, value: Option<Vec<u16>>) -> i32 {
        match operation {
            abi::CHECK_CLOSE | abi::CHECK_WRITER_CLOSE => {
                return if self.closed {
                    abi::CLOSED
                } else if operation == abi::CHECK_CLOSE
                    && (!self.root_written || !self.stack.is_empty())
                {
                    abi::INCOMPLETE
                } else {
                    abi::OK
                };
            }
            abi::DID_CLOSE => self.closed = true,
            _ if self.closed => return abi::INVALID,
            abi::KEY => match self.stack.last_mut().map(|frame| &mut frame.scope) {
                Some(Scope::Object { pending_key }) if !*pending_key => {
                    let Some(name) = name else {
                        return abi::INVALID;
                    };
                    *pending_key = true;
                    self.named_prefix(name);
                }
                _ => return abi::INVALID,
            },
            abi::END => match self.stack.last().map(|frame| &frame.scope) {
                Some(Scope::Array) => {
                    self.stack.pop();
                    self.line_break();
                    self.output.push_back(u16::from(b']'));
                }
                Some(Scope::Object { pending_key: false }) => {
                    self.stack.pop();
                    self.line_break();
                    self.output.push_back(u16::from(b'}'));
                }
                _ => return abi::INVALID,
            },
            _ if !self.allows_value(name.is_some()) => return abi::INVALID,
            abi::VALUE => {
                let Some(value) = value else {
                    return abi::BAD_NUMBER;
                };
                self.begin_value(name);
                self.output.extend(value);
            }
            abi::START_OBJECT | abi::START_ARRAY => {
                self.begin_value(name);
                let (scope, delimiter) = if operation == abi::START_OBJECT {
                    (Scope::Object { pending_key: false }, b'{')
                } else {
                    (Scope::Array, b'[')
                };
                self.stack.push(Frame {
                    scope,
                    written: false,
                });
                self.output.push_back(u16::from(delimiter));
            }
            _ => return abi::INVALID,
        }
        abi::OK
    }
}

fn indent(depth: usize, output: &mut impl Extend<u16>) {
    output.extend([u16::from(b'\n')]);
    output.extend(std::iter::repeat_n(u16::from(b' '), depth * 4));
}

fn format_value(value: &Json, depth: usize, target: &mut Vec<u16>) -> Result<()> {
    match value.kind() {
        doc::OBJECT => {
            target.push(u16::from(b'{'));
            for (index, (key, value)) in value.object_members().into_iter().enumerate() {
                if index != 0 {
                    target.push(u16::from(b','));
                }
                indent(depth + 1, target);
                quote(&key.encode_utf16().collect::<Vec<_>>(), target);
                target.extend([u16::from(b':'), u16::from(b' ')]);
                format_value(&value, depth + 1, target)?;
            }
            indent(depth, target);
            target.push(u16::from(b'}'));
        }
        doc::ARRAY => {
            target.push(u16::from(b'['));
            for index in 0..value.size() {
                if index != 0 {
                    target.push(u16::from(b','));
                }
                indent(depth + 1, target);
                let value = value
                    .item(index)
                    .context("missing generated JSON array element")?;
                format_value(&value, depth + 1, target)?;
            }
            indent(depth, target);
            target.push(u16::from(b']'));
        }
        _ => target.extend(sonic_rs::to_string(value)?.encode_utf16()),
    }
    Ok(())
}

fn quote(output: &[u16], target: &mut impl Extend<u16>) {
    target.extend([u16::from(b'"')]);
    for &unit in output {
        let escape = match unit {
            0x08 => b'b',
            0x09 => b't',
            0x0a => b'n',
            0x0c => b'f',
            0x0d => b'r',
            0x22 => b'"',
            0x5c => b'\\',
            0..=0x1f => {
                let digits = b"0123456789abcdef";
                target.extend(
                    [
                        b'\\',
                        b'u',
                        b'0',
                        b'0',
                        digits[(unit >> 4) as usize],
                        digits[(unit & 15) as usize],
                    ]
                    .map(u16::from),
                );
                continue;
            }
            _ => {
                target.extend([unit]);
                continue;
            }
        };
        target.extend([u16::from(b'\\'), u16::from(escape)]);
    }
    target.extend([u16::from(b'"')]);
}

fn render<T: 'static>(
    caller: &mut Caller<'_, T>,
    kind: i32,
    bits: i64,
    text: Option<GuestArray>,
    value: Option<Handle>,
    indent: Option<usize>,
) -> Result<Option<Vec<u16>>> {
    let rendered = match kind {
        doc::JSON_REFERENCE => {
            let value = if let Some(value) = value {
                stored(caller, &value)?.clone()
            } else {
                let text = string(caller, &text.context("missing JSON value text")?)?;
                Json::Parsed(sonic_rs::from_str(&text)?)
            };
            if let Some(depth) = indent {
                let mut result = Vec::new();
                format_value(&value, depth, &mut result)?;
                return Ok(Some(result));
            }
            sonic_rs::to_string(&value)?
        }
        doc::JSON_STRING => {
            let value = units(caller, &text.context("missing JSON generator string")?)?;
            let mut quoted = Vec::new();
            quote(&value, &mut quoted);
            return Ok(Some(quoted));
        }
        doc::JSON_INTEGER => bits.to_string(),
        doc::JSON_ARBITRARY_PRECISION => {
            string(caller, &text.context("missing JSON generator number")?)?
        }
        doc::JSON_DOUBLE | doc::JSON_LEGACY_DOUBLE => {
            if !f64::from_bits(bits as u64).is_finite() {
                return Ok(None);
            }
            if kind == doc::JSON_LEGACY_DOUBLE {
                archive_runtime::legacy_floating_text(bits, true)
            } else {
                archive_runtime::floating_text(bits, true)
            }
        }
        doc::JSON_BOOLEAN => (bits != 0).to_string(),
        doc::JSON_NULL => String::from("null"),
        _ => bail!("invalid JSON generator value kind"),
    };
    Ok(Some(rendered.encode_utf16().collect()))
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::JsonQuote.name(),
        |mut caller: Caller<'_, T>, text: GuestArray| -> Result<GuestArray> {
            let input = units(&mut caller, &text)?;
            let mut output = Vec::with_capacity(input.len() + 2);
            quote(&input, &mut output);
            char_array(&mut caller, &text, output)
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonGeneratorNew.name(),
        |mut caller: Caller<'_, T>| ExternRef::new(&mut caller, Mutex::new(Generator::default())),
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonGeneratorPretty.name(),
        |mut caller: Caller<'_, T>| {
            ExternRef::new(
                &mut caller,
                Mutex::new(Generator {
                    pretty: true,
                    ..Generator::default()
                }),
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonGeneratorStep.name(),
        |mut caller: Caller<'_, T>,
         state: Handle,
         operation: i32,
         name: Option<GuestArray>,
         kind: i32,
         bits: i64,
         text: Option<GuestArray>,
         value: Option<Handle>| {
            let name = name.map(|name| units(&mut caller, &name)).transpose()?;
            let value = if operation == abi::VALUE {
                let indent = {
                    let generator = data::<Mutex<Generator>, _>(&caller, &state)?
                        .lock()
                        .expect("JSON generator");
                    generator.pretty.then_some(generator.stack.len())
                };
                render(&mut caller, kind, bits, text, value, indent)?
            } else {
                None
            };
            Ok(data::<Mutex<Generator>, _>(&caller, &state)?
                .lock()
                .expect("JSON generator")
                .step(operation, name.as_deref(), value))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::JsonGeneratorDrain.name(),
        |mut caller: Caller<'_, T>,
         state: Handle,
         consumed: i32,
         flush: i32,
         template: GuestArray| {
            let consumed =
                usize::try_from(consumed).context("invalid JSON generator output count")?;
            let units = {
                let mut generator = data::<Mutex<Generator>, _>(&caller, &state)?
                    .lock()
                    .expect("JSON generator");
                if consumed > generator.output.len() {
                    bail!("invalid JSON generator output count");
                }
                generator.output.drain(..consumed);
                let amount = generator.output.len().min(BUFFER_SIZE);
                if generator.output.len() <= BUFFER_SIZE
                    && generator.output.capacity() > 2 * BUFFER_SIZE
                {
                    generator.output.shrink_to(BUFFER_SIZE);
                }
                if amount == 0 || amount < BUFFER_SIZE && flush == 0 {
                    return Ok(None);
                }
                generator
                    .output
                    .iter()
                    .take(amount)
                    .copied()
                    .collect::<Vec<_>>()
            };
            char_array(&mut caller, &template, units).map(Some)
        },
    )?;
    Ok(())
}
