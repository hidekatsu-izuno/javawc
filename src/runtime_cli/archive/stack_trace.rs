use crate::runtime_cli::archive::object::RootedGcExt as _;
use crate::runtime_cli::archive::object::{Payload, PayloadAllocator};

use anyhow::Context;
use unjw::wasm::archive_runtime::{self as abi, Import, stack_trace as metadata};
use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, Linker, Module, Result, Rooted, StructRef, Val, WasmBacktrace,
};

use super::{
    Runtime,
    http::{GuestArray, char_array},
};

#[derive(Default)]
pub(super) struct Traces(Vec<ImageTraces>);

struct ImageTraces {
    image: Module,
    locations: metadata::TraceMap,
    // Keep the compiler's names as keys. The runtime can assign $Proxy0
    // to the class originally called $Proxy1 and vice versa.
    proxies: std::collections::HashMap<String, (String, Option<String>)>,
}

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
    pub(super) fn register_proxy(
        &mut self,
        image: &Module,
        original: String,
        actual: String,
        module: Option<String>,
    ) {
        if let Some(map) = self
            .0
            .iter_mut()
            .find(|map| Module::same(&map.image, image))
        {
            map.proxies.insert(original, (actual, module));
        }
    }

    pub fn register(&mut self, module: &Module, bytes: &[u8]) -> anyhow::Result<()> {
        if let Some(bytes) = section(bytes) {
            let locations =
                metadata::decode(bytes).context("reading archive Java stack locations")?;
            self.0.push(ImageTraces {
                image: module.clone(),
                locations,
                proxies: Default::default(),
            });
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
            // StackWalker supplies a frame prototype in the array. Throwable
            // passes an empty array and keeps its original element layout.
            let walker = if array.len(&caller)? == 0 {
                None
            } else {
                let prototype = array
                    .get(&mut caller, 0)?
                    .unwrap_anyref()
                    .ok_or_else(|| wasmtime::Error::msg("missing StackFrame template"))?
                    .unwrap_rooted_struct(&mut caller)?;
                let flags = prototype.payload_field(&mut caller, 3)?.unwrap_i32();
                let ty = prototype.ty(&caller)?;
                Some((PayloadAllocator::new(&mut caller, ty), flags))
            };
            let trace = WasmBacktrace::force_capture(&caller);
            let maps = &runtime(caller.data_mut()).traces.0;
            let mut frames = Vec::new();
            let mut initializing = None;
            let mut wrapping = None;
            let mut failure = None;
            for (depth, frame) in trace.frames().iter().enumerate() {
                let Some(map) = maps
                    .iter()
                    .find(|map| Module::same(&map.image, frame.module()))
                else {
                    continue;
                };
                let locations = &map.locations;
                let index = frame.func_index();
                let init = &locations.initialization;
                if init.remote_calls.contains(&index) {
                    break;
                }
                if let Some(&slot) = init.failures.get(&index) {
                    failure = Some((frame.module(), slot));
                    continue;
                }
                if init.target_exception == Some(index) {
                    wrapping = Some(frame.module());
                    continue;
                }
                if init.initializers.contains(&index) {
                    initializing = Some(frame.module());
                    continue;
                }
                // A class initializer can be entered through ordinary bytecode
                // inside a reflected target. Only expand an accessor when no
                // intervening Java frame has been encountered.
                let caller = || {
                    trace
                        .frames()
                        .get(depth + 1)
                        .filter(|next| Module::same(frame.module(), next.module()))
                        .map(|next| next.func_index())
                };
                let accessor = init.accessors.get(&index).or_else(|| {
                    let (dispatch, slot) = init.handles.get(&index)?;
                    (caller() == Some(*dispatch)).then_some(slot)
                });
                // Class.newInstance delegates to the same constructor dispatcher.
                // Select its caller path once, at the dispatcher frame.
                let class_new = accessor
                    .and_then(|_| caller())
                    .filter(|next| init.class_new.contains_key(next));
                let chain = if let Some(slot) = accessor
                    && initializing.is_some_and(|module| {
                        // A defined class runs its initializer in its own image.
                        // Only an application reflection call can bridge that
                        // boundary without an intervening Java frame.
                        Module::same(module, frame.module())
                            || init.invocations.contains_key(&index)
                    }) {
                    let slot = class_new
                        .and_then(|next| init.class_new.get(&next))
                        .unwrap_or(slot);
                    init.chains.get(*slot)
                } else if accessor.is_some()
                    && let Some(&(invoke, wrap)) = init.invocations.get(&class_new.unwrap_or(index))
                {
                    let wrapper =
                        wrapping.is_some_and(|module| Module::same(module, frame.module()));
                    let slot = failure
                        .filter(|(module, _)| Module::same(module, frame.module()))
                        .map(|(_, slot)| slot)
                        .unwrap_or(if wrapper { wrap } else { invoke });
                    init.chains.get(slot)
                } else {
                    locations.platform.get(&index)
                };
                if accessor.is_some() || chain.is_some() {
                    initializing = None;
                }
                if accessor.is_some() || chain.is_some() || locations.frames.contains_key(&index) {
                    wrapping = None;
                    failure = None;
                }
                if let Some(chain) = chain {
                    for origin in chain {
                        if walker.as_ref().is_some_and(|(_, flags)| {
                            flags & 12 == 0
                                && (origin.class.starts_with("java.lang.reflect.")
                                    || origin.class.starts_with("jdk.internal.reflect.")
                                    || origin.class.starts_with("sun.reflect."))
                        }) {
                            continue;
                        }
                        if walker.is_none() && frames.len() >= 1024 {
                            break;
                        }
                        let (class, module) = map
                            .proxies
                            .get(&origin.class)
                            .map(|(name, module)| (name, module))
                            .unwrap_or((&origin.class, &origin.module));
                        frames.push((
                            class.clone(),
                            origin.method.clone(),
                            origin.file.clone(),
                            (origin.loader.clone(), None),
                            module.clone(),
                            origin.version.clone(),
                            false,
                            origin.line,
                            None,
                            -1,
                        ));
                    }
                } else if let Some(origin) = locations.frames.get(&index) {
                    let offset = frame.func_offset();
                    // A static method's generated prologue can initialize the
                    // declaring class before any Java instruction has executed.
                    if offset.is_some_and(|offset| offset < origin.entry) {
                        continue;
                    }
                    initializing = None;
                    if walker.is_none() && frames.is_empty() && origin.hidden_at_capture {
                        continue;
                    }
                    let line = offset
                        .and_then(|offset| {
                            let next = origin.lines.partition_point(|&(start, _)| start <= offset);
                            next.checked_sub(1).map(|index| origin.lines[index].1)
                        })
                        .unwrap_or(-1);
                    let (line, bci) = if line < -2 {
                        origin
                            .sites
                            .get((-3 - line) as usize)
                            .copied()
                            .unwrap_or((-1, -1))
                    } else {
                        (line, -1)
                    };
                    let module = origin
                        .class
                        .rsplit_once('.')
                        .and_then(|(package, _)| init.packages.get(package));
                    frames.push((
                        origin.class.clone(),
                        origin.method.clone(),
                        origin.file.clone(),
                        (
                            if origin.app_loader {
                                Some("app".to_owned())
                            } else {
                                locations.loader.clone()
                            },
                            origin.definition,
                        ),
                        module.map(|(name, _)| name.clone()),
                        module.and_then(|(_, version)| version.clone()),
                        module.is_some(),
                        line,
                        walker.as_ref().map(|_| origin.descriptor.clone()),
                        bci,
                    ));
                }
                if walker.is_none() && frames.len() == 1024 {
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
            for (
                class,
                method,
                file,
                (mut loader, definition),
                module,
                version,
                application,
                line,
                descriptor,
                bci,
            ) in frames
            {
                let name = text(Some(&class), &string_allocator, &chars, &mut caller)?;
                let method = text(Some(&method), &string_allocator, &chars, &mut caller)?;
                let file = text(file.as_deref(), &string_allocator, &chars, &mut caller)?;
                let mut display = if application {
                    metadata::SHOW_VERSION
                } else {
                    0
                };
                if let Some(id) = definition
                    && let Some((name, custom)) =
                        super::dynamic_classes::trace_loader(&mut caller, runtime, id)?
                {
                    loader = name;
                    if custom {
                        display |= metadata::SHOW_LOADER;
                    }
                }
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
                        Val::I32(display),
                    ],
                )?;
                let value = Val::AnyRef(Some(element.to_anyref().into()));
                if let Some((allocator, flags)) = &walker {
                    let descriptor = text(
                        descriptor.as_deref(),
                        &string_allocator,
                        &chars,
                        &mut caller,
                    )?;
                    let mirror = if flags & metadata::RETAIN_CLASS_REFERENCE != 0
                        && let Some(id) = definition
                    {
                        runtime(caller.data_mut())
                            .defined_classes
                            .mirror(id)?
                            .upgrade(&mut caller)?
                    } else {
                        None
                    };
                    let fields = [
                        value,
                        descriptor,
                        Val::I32(bci),
                        Val::I32(*flags),
                        Val::AnyRef(mirror.map(Into::into)),
                    ];
                    let frame = PayloadAllocator::allocate(&mut caller, allocator, &fields)?;
                    result.push(Val::AnyRef(Some(frame.to_anyref().into())));
                } else {
                    result.push(value);
                }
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
        PayloadAllocator::allocate(caller, allocator, &[Val::AnyRef(Some(chars.to_anyref().into()))])?;
    Ok(Val::AnyRef(Some(string.to_anyref().into())))
}
