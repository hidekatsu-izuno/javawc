use crate::runtime_cli::archive::object::PayloadAllocator;

use anyhow::Context;
use javawc::wasm::archive_runtime::{self as abi, Import, stack_trace as metadata};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, Linker, Module, Result, Rooted, StructRef, Val, WasmBacktrace,
};

use super::{
    Runtime,
    http::{GuestArray, char_array},
};

#[derive(Default)]
pub(super) struct Traces(Vec<(Module, metadata::TraceMap)>);

pub(in crate::runtime_cli) fn section(bytes: &[u8]) -> Option<&[u8]> {
    use wasmparser::{Parser, Payload};
    if !Parser::is_core_wasm(bytes) {
        return None;
    }
    Parser::new(0)
        .parse_all(bytes)
        .map_while(std::result::Result::ok)
        .find_map(|payload| match payload {
            Payload::CustomSection(section) if section.name() == metadata::SECTION => {
                Some(section.data())
            }
            _ => None,
        })
}

impl Traces {
    pub fn register(&mut self, module: &Module, bytes: &[u8]) -> anyhow::Result<()> {
        if let Some(bytes) = section(bytes) {
            let locations =
                metadata::decode(bytes).context("reading archive Java stack locations")?;
            self.0.push((module.clone(), locations));
        }
        Ok(())
    }
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::CaptureStackTrace.name(),
        move |mut caller: Caller<'_, T>,
              array: GuestArray,
              element: Rooted<StructRef>,
              string: Rooted<StructRef>,
              chars: GuestArray|
              -> Result<GuestArray> {
            let trace = WasmBacktrace::force_capture(&caller);
            let maps = &runtime(caller.data_mut()).traces.0;
            let mut frames = Vec::new();
            for frame in trace.frames() {
                let Some((_, locations)) = maps
                    .iter()
                    .find(|(module, _)| Module::same(module, frame.module()))
                else {
                    continue;
                };
                let index = frame.func_index();
                if let Some(chain) = locations.platform.get(&index) {
                    for origin in chain.iter().take(1024 - frames.len()) {
                        frames.push((
                            origin.class.clone(),
                            origin.method.clone(),
                            origin.file.clone(),
                            origin.loader.clone(),
                            origin.module.clone(),
                            origin.version.clone(),
                            origin.line,
                        ));
                    }
                } else if let Some(origin) = locations.frames.get(&index) {
                    let offset = frame.func_offset();
                    if offset.is_some_and(|offset| offset < origin.entry)
                        || frames.is_empty() && origin.hidden_at_capture
                    {
                        continue;
                    }
                    let line = offset
                        .and_then(|offset| {
                            let next = origin.lines.partition_point(|&(start, _)| start <= offset);
                            next.checked_sub(1).map(|index| origin.lines[index].1)
                        })
                        .unwrap_or(-1);
                    frames.push((
                        origin.class.clone(),
                        origin.method.clone(),
                        origin.file.clone(),
                        locations.loader.clone(),
                        None,
                        None,
                        line,
                    ));
                }
                if frames.len() == 1024 {
                    break;
                }
            }

            let string_ty = string.ty(&caller)?;
            let string_allocator = PayloadAllocator::new(&mut caller, string_ty);
            let element_ty = element.ty(&caller)?;
            let element_allocator = PayloadAllocator::new(&mut caller, element_ty);
            let array_ty = array.ty(&caller)?;
            let array_allocator = ArrayRefPre::new(&mut caller, array_ty);
            let mut result = Vec::with_capacity(frames.len());
            for (class, method, file, loader, module, version, line) in frames {
                let name = text(Some(&class), &string_allocator, &chars, &mut caller)?;
                let method = text(Some(&method), &string_allocator, &chars, &mut caller)?;
                let file = text(file.as_deref(), &string_allocator, &chars, &mut caller)?;
                let loader = text(loader.as_deref(), &string_allocator, &chars, &mut caller)?;
                let version = text(version.as_deref(), &string_allocator, &chars, &mut caller)?;
                let module = text(module.as_deref(), &string_allocator, &chars, &mut caller)?;
                let element = PayloadAllocator::allocate(
                    &mut caller,
                    &element_allocator,
                    &[
                        name,
                        method,
                        file,
                        Val::I32(line),
                        loader,
                        module,
                        version,
                        Val::I32(0),
                    ],
                )?;
                result.push(Val::AnyRef(Some(element.to_anyref())));
            }
            ArrayRef::new_fixed(&mut caller, &array_allocator, &result)
        },
    )?;
    Ok(())
}

fn text<T>(
    value: Option<&str>,
    allocator: &PayloadAllocator,
    template: &GuestArray,
    caller: &mut Caller<'_, T>,
) -> Result<Val> {
    let Some(value) = value else {
        return Ok(Val::AnyRef(None));
    };
    let chars = char_array(caller, template, value.encode_utf16())?;
    let string =
        PayloadAllocator::allocate(caller, allocator, &[Val::AnyRef(Some(chars.to_anyref()))])?;
    Ok(Val::AnyRef(Some(string.to_anyref())))
}
