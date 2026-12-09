//! Java class definitions whose bytes arrive after the archive has been linked.

use std::{collections::HashMap, sync::Arc};

use javawc::{
    java::JavaVersion,
    wasm::{
        archive_runtime::{Import, MODULE},
        dynamic_class::{self, Class},
    },
};
use wasmtime::{
    AsContext, AsContextMut, Caller, EqRef, ExternRef, Instance, Linker, Module, Result, Rooted,
    StructRef, ThrownException, TypedFunc, Val, WeakGcRef, error::Context,
};

use super::{
    http::{GuestArray, array, char_array, units},
    object::Payload,
};

type Token = Rooted<ExternRef>;
type Object = Rooted<StructRef>;

struct Prepared {
    id: i32,
    class: Arc<Class>,
}

struct Definition {
    class: Arc<Class>,
    mirror: WeakGcRef,
    image: Option<Instance>,
    method_ids: Vec<i32>,
}

#[derive(Default)]
pub(super) struct DefinedClasses {
    issued_classes: i32,
    classes: HashMap<i32, Definition>,
    methods: Vec<Option<(i32, usize)>>,
    epoch: u64,
}

impl DefinedClasses {
    fn prune(&mut self, epoch: u64) {
        if self.epoch == epoch {
            return;
        }
        self.epoch = epoch;
        self.classes.retain(|_, class| {
            if class.mirror.is_cleared() {
                for &id in &class.method_ids {
                    self.methods[method_slot(id)] = None;
                }
                false
            } else {
                true
            }
        });
    }
}

fn method_slot(id: i32) -> usize {
    (!id) as usize
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut super::Runtime,
    wasi: super::WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::PrepareDefinedClass.name(),
        move |mut caller: Caller<'_, T>,
              requested: Option<GuestArray>,
              bytes: GuestArray,
              offset: i32,
              count: i32,
              chars: GuestArray,
              release: i32,
              preview: i32,
              remap: i32| {
            let target = release
                .to_string()
                .parse::<JavaVersion>()
                .map_err(|error| wasmtime::format_err!("{error}"))?;
            let requested = requested
                .as_ref()
                .map(|name| units(&mut caller, name).map(|text| String::from_utf16_lossy(&text)))
                .transpose()?;
            let selected = bytes
                .elems(&mut caller)?
                .skip(offset as usize)
                .take(count as usize)
                .map(|value| value.unwrap_i32() as u8)
                .collect::<Vec<_>>();
            let class = match prepare(
                selected,
                requested.as_deref(),
                target,
                preview != 0,
                remap != 0,
            ) {
                Ok(class) => class,
                Err((kind, message)) => {
                    let detail = char_array(&mut caller, &chars, message.encode_utf16())?;
                    return Ok((None, kind, 0, Some(detail), None, 0));
                }
            };
            let epoch = caller.as_context().gc_weak_collection_epoch();
            let classes = &mut state(caller.data_mut()).defined_classes;
            classes.prune(epoch);
            let id = dynamic_class::CLASS_ID_BASE
                .checked_add(classes.issued_classes)
                .filter(|&id| id < i32::MAX)
                .context("runtime-defined Java class identifiers exhausted")?;
            classes.issued_classes += 1;
            let name = char_array(
                &mut caller,
                &chars,
                class.name().replace('/', ".").encode_utf16(),
            )?;
            let parent = class
                .superclass()
                .map(|parent| {
                    char_array(&mut caller, &chars, parent.replace('/', ".").encode_utf16())
                })
                .transpose()?;
            let flags = i32::from(class.access());
            let token = ExternRef::new(
                &mut caller,
                Prepared {
                    id,
                    class: Arc::new(class),
                },
            )?;
            Ok((Some(token), 0, id, Some(name), parent, flags))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PreparedClassKind.name(),
        move |caller: Caller<'_, T>, token: Token| {
            let prepared = token
                .data(&caller)?
                .and_then(|value| value.downcast_ref::<Prepared>())
                .context("invalid class definition")?;
            Ok(prepared.class.kind_flags())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PreparedClassInterface.name(),
        move |mut caller: Caller<'_, T>, token: Token, index: i32, chars: GuestArray| {
            let prepared = token
                .data(&caller)?
                .and_then(|value| value.downcast_ref::<Prepared>())
                .context("invalid class definition")?;
            let class = Arc::clone(&prepared.class);
            class
                .interface(index as usize)
                .map(|name| char_array(&mut caller, &chars, name.replace('/', ".").encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PreparedClassSamePackage.name(),
        move |mut caller: Caller<'_, T>, token: Token, parent: GuestArray| {
            let binary = String::from_utf16_lossy(&units(&mut caller, &parent)?);
            let prepared = token
                .data(&caller)?
                .and_then(|value| value.downcast_ref::<Prepared>())
                .context("invalid class definition")?;
            let package = |name: &str, separator| {
                name.rsplit_once(separator)
                    .map_or(String::new(), |(package, _)| package.replace('/', "."))
            };
            Ok(i32::from(
                package(prepared.class.name(), '/') == package(&binary, '.'),
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::PublishDefinedClass.name(),
        move |mut caller: Caller<'_, T>, token: Token, mirror: Object| -> Result<()> {
            let prepared = token
                .data(&caller)?
                .and_then(|value| value.downcast_ref::<Prepared>())
                .context("invalid class definition")?;
            let (id, class) = (prepared.id, prepared.class.clone());
            let mirror = WeakGcRef::new(&mut caller, mirror.to_anyref())?;
            let classes = &mut state(caller.data_mut()).defined_classes;
            let mut method_ids = Vec::new();
            for (index, _) in class.methods().enumerate() {
                let slot = i32::try_from(classes.methods.len())
                    .context("runtime-defined Java method identifiers exhausted")?;
                method_ids.push(!slot);
                classes.methods.push(Some((id, index)));
            }
            classes.classes.insert(
                id,
                Definition {
                    class,
                    mirror,
                    image: None,
                    method_ids,
                },
            );
            Ok(())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DefinedClassSimpleName.name(),
        move |mut caller: Caller<'_, T>, id: i32, chars: GuestArray| {
            let class = state(caller.data_mut())
                .defined_classes
                .classes
                .get(&id)
                .context("runtime-defined class metadata is missing")?
                .class
                .clone();
            char_array(&mut caller, &chars, class.simple_name().encode_utf16())
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DefinedClassEnclosingName.name(),
        move |mut caller: Caller<'_, T>, id: i32, chars: GuestArray| {
            let class = state(caller.data_mut())
                .defined_classes
                .classes
                .get(&id)
                .map(|definition| Arc::clone(&definition.class));
            class
                .as_ref()
                .and_then(|class| class.enclosing_class_name())
                .map(|name| char_array(&mut caller, &chars, name.replace('/', ".").encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DefinedEnclosingExecutable.name(),
        move |mut caller: Caller<'_, T>, id: i32, constructor: i32, chars: GuestArray| {
            let class = state(caller.data_mut())
                .defined_classes
                .classes
                .get(&id)
                .map(|definition| Arc::clone(&definition.class));
            let Some((name, descriptor)) = class
                .as_ref()
                .and_then(|class| class.enclosing_executable(constructor != 0))
            else {
                return Ok((None, None));
            };
            Ok((
                Some(char_array(&mut caller, &chars, name.encode_utf16())?),
                Some(char_array(&mut caller, &chars, descriptor.encode_utf16())?),
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::LookupDefinedExecutable.name(),
        move |mut caller: Caller<'_, T>,
              owner: i32,
              name: GuestArray,
              descriptor: GuestArray,
              integers: GuestArray| {
            let name = String::from_utf16_lossy(&units(&mut caller, &name)?);
            let descriptor = String::from_utf16_lossy(&units(&mut caller, &descriptor)?);
            let Some(definition) = state(caller.data_mut()).defined_classes.classes.get(&owner)
            else {
                return Ok((0, 0, 0, None));
            };
            let Some((index, method)) = definition
                .class
                .methods()
                .enumerate()
                .find(|(_, method)| method.name == name && method.descriptor == descriptor)
            else {
                // A positive ID distinguishes an existing declaration outside
                // the runtime compiler's callable method set from a missing one.
                let exists = definition.class.declares_executable(&name, &descriptor);
                return Ok((i32::from(exists), 0, 0, None));
            };
            let public_class = if definition.class.is_public() {
                dynamic_class::PUBLIC_DECLARING_CLASS
            } else {
                0
            };
            let id = definition.method_ids[index];
            let result = i32::from(method.result);
            let access = i32::from(method.access) | public_class;
            let parameters: Vec<_> = method
                .parameters
                .iter()
                .map(|ty| Val::I32(i32::from(*ty)))
                .collect();
            Ok((
                id,
                result,
                access,
                Some(array(&mut caller, &integers, &parameters)?),
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DefinedClassAnnotations.name(),
        move |mut caller: Caller<'_, T>, id: i32, name: Option<GuestArray>| {
            let name = name
                .as_ref()
                .map(|name| {
                    units(&mut caller, name)
                        .map(|text| String::from_utf16_lossy(&text).replace('.', "/"))
                })
                .transpose()?;
            let classes = &state(caller.data_mut()).defined_classes;
            Ok(classes
                .classes
                .get(&id)
                .map_or(0, |class| class.class.annotation_bits(name.as_deref())))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DefinedClassInterface.name(),
        move |mut caller: Caller<'_, T>, id: i32, index: i32, chars: GuestArray| {
            let class = state(caller.data_mut())
                .defined_classes
                .classes
                .get(&id)
                .map(|definition| Arc::clone(&definition.class));
            class
                .as_ref()
                .and_then(|class| class.interface(index as usize))
                .map(|name| char_array(&mut caller, &chars, name.replace('/', ".").encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DefinedClassPermits.name(),
        move |mut caller: Caller<'_, T>, id: i32, index: i32, chars: GuestArray| {
            let class = state(caller.data_mut())
                .defined_classes
                .classes
                .get(&id)
                .map(|definition| Arc::clone(&definition.class));
            let Some(names) = class
                .as_ref()
                .and_then(|class| class.permitted_subclasses())
            else {
                return Ok((-1, None));
            };
            let name = names
                .get(index as usize)
                .map(|name| char_array(&mut caller, &chars, name.replace('/', ".").encode_utf16()))
                .transpose()?;
            Ok((names.len() as i32, name))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::DefinedClassAllowsSubtype.name(),
        move |mut caller: Caller<'_, T>, id: i32, name: GuestArray| {
            let name = String::from_utf16_lossy(&units(&mut caller, &name)?).replace('.', "/");
            let classes = &state(caller.data_mut()).defined_classes;
            let permitted = classes
                .classes
                .get(&id)
                .and_then(|definition| definition.class.permitted_subclasses())
                .is_some_and(|names| names.contains(&name));
            Ok(i32::from(permitted))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::LookupDefinedMethod.name(),
        move |mut caller: Caller<'_, T>,
              id: i32,
              name: GuestArray,
              parameters: Option<GuestArray>,
              public_only: i32| {
            let name = String::from_utf16_lossy(&units(&mut caller, &name)?);
            let Some(parameters) = signature_parameters(&mut caller, parameters)? else {
                return Ok((0, 0, 0));
            };
            let classes = &state(caller.data_mut()).defined_classes;
            let Some(definition) = classes.classes.get(&id) else {
                return Ok((0, 0, 0));
            };
            let matching = definition.class.methods().enumerate().find(|(_, method)| {
                method.name == name
                    && method.parameters == parameters
                    && (public_only == 0 || method.is_public())
            });
            Ok(matching.map_or((0, 0, 0), |(index, method)| {
                let public_class = if definition.class.is_public() {
                    dynamic_class::PUBLIC_DECLARING_CLASS
                } else {
                    0
                };
                (
                    definition.method_ids[index],
                    i32::from(method.result),
                    i32::from(method.access) | public_class,
                )
            }))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::ReadDefinedParameters.name(),
        move |mut caller: Caller<'_, T>,
              id: i32,
              names: GuestArray,
              flags: GuestArray,
              chars: GuestArray| {
            let classes = &state(caller.data_mut()).defined_classes;
            let (class_id, index) = classes
                .methods
                .get(method_slot(id))
                .and_then(|entry| *entry)
                .context("unknown dynamically defined method")?;
            let definition = classes
                .classes
                .get(&class_id)
                .context("unknown dynamically defined class")?;
            let method = definition
                .class
                .methods()
                .nth(index)
                .context("unknown dynamically defined method")?;
            let parameters = match definition.class.method_parameters(&method) {
                Ok(parameters) => parameters,
                Err(message) => {
                    return Ok((None, None, Some(char_array(&mut caller, &chars, message)?)));
                }
            };
            let mut name_values = Vec::with_capacity(parameters.len());
            let mut flag_values = Vec::with_capacity(parameters.len());
            for parameter in parameters {
                let name = char_array(&mut caller, &chars, parameter.name)?;
                name_values.push(Val::AnyRef(Some(name.into())));
                flag_values.push(Val::I32(
                    parameter.flags
                        | (i32::from(parameter.name_present)
                            * dynamic_class::PARAMETER_NAME_PRESENT),
                ));
            }
            Ok((
                Some(array(&mut caller, &names, &name_values)?),
                Some(array(&mut caller, &flags, &flag_values)?),
                None,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::CallDefinedMethod.name(),
        move |mut caller: Caller<'_, T>, id: i32, args: Option<GuestArray>, chars: GuestArray| {
            invoke(&mut caller, state, wasi, id, args, chars)
        },
    )?;
    Ok(())
}

fn signature_parameters<T>(
    caller: &mut Caller<'_, T>,
    parameters: Option<GuestArray>,
) -> Result<Option<Vec<u8>>> {
    let Some(parameters) = parameters else {
        return Ok(Some(Vec::new()));
    };
    let fields: Vec<_> = parameters.elems(&mut *caller)?.collect();
    let mut result = Vec::with_capacity(fields.len());
    for value in fields {
        let Some(class) = value.anyref().flatten() else {
            return Ok(None);
        };
        let Some(class) = class.as_struct(&*caller)? else {
            return Ok(None);
        };
        let id = class.payload_field(&mut *caller, 3)?.unwrap_i32();
        let Some(primitive) = dynamic_class::PRIMITIVE_DESCRIPTORS.get(!id as usize) else {
            return Ok(None);
        };
        result.push(*primitive);
    }
    Ok(Some(result))
}

type Outcome = (i64, i32, i32, Option<GuestArray>);

fn invoke<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut super::Runtime,
    wasi: super::WasiAccess<T>,
    id: i32,
    args: Option<GuestArray>,
    chars: GuestArray,
) -> Result<Outcome> {
    let (class_id, method, class, image) = {
        let classes = &state(caller.data_mut()).defined_classes;
        let (class_id, method) = if id < 0 {
            let &(class_id, index) = classes
                .methods
                .get(method_slot(id))
                .and_then(Option::as_ref)
                .context("unknown runtime-defined Java method")?;
            (class_id, Some(index))
        } else {
            (id, None)
        };
        let entry = classes
            .classes
            .get(&class_id)
            .context("unknown runtime-defined Java class")?;
        (class_id, method, Arc::clone(&entry.class), entry.image)
    };
    let method = method
        .map(|index| {
            class
                .methods()
                .nth(index)
                .context("missing runtime-defined method")
        })
        .transpose()?;
    let args = if let Some(method) = &method {
        let Some(args) = arguments(caller, args, method.parameters)? else {
            return Ok((0, 0, dynamic_class::BAD_ARGUMENT, None));
        };
        args
    } else {
        Vec::new()
    };
    let image = match image {
        Some(image) => image,
        None => {
            let instance = instantiate(caller, state, wasi, &class);
            match instance {
                Ok(image) => {
                    state(caller.data_mut())
                        .defined_classes
                        .classes
                        .get_mut(&class_id)
                        .expect("pending runtime-defined class")
                        .image = Some(image);
                    image
                }
                Err(error) => return unlinked(caller, &chars, error),
            }
        }
    };
    let initialize = image.get_typed_func::<(), ()>(&mut *caller, dynamic_class::INITIALIZER)?;
    if let Err(error) = initialize.call(&mut *caller, ()) {
        return invocation_failure(
            caller,
            image,
            &chars,
            error,
            dynamic_class::INITIALIZATION_EXCEPTION,
        );
    }
    let Some(method) = method else {
        return Ok((0, i32::from(b'V'), 0, None));
    };
    let export = format!("{}{}", method.name, method.descriptor);
    let function = image
        .get_func(&mut *caller, &export)
        .context("missing runtime-defined method")?;
    let mut results = [Val::I32(0)];
    if let Err(error) = function.call(
        &mut *caller,
        &args,
        &mut results[..usize::from(method.result != b'V')],
    ) {
        return invocation_failure(caller, image, &chars, error, dynamic_class::BODY_EXCEPTION);
    }
    let bits = match results[0] {
        Val::I32(value) => i64::from(value),
        Val::I64(value) => value,
        Val::F32(value) => i64::from(value),
        Val::F64(value) => value as i64,
        _ => unreachable!("runtime-defined methods return primitive values"),
    };
    Ok((bits, i32::from(method.result), 0, None))
}

fn instantiate<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut super::Runtime,
    wasi: super::WasiAccess<T>,
    class: &Class,
) -> anyhow::Result<Instance> {
    let wasm = class.compile()?;
    let module =
        Module::new(caller.engine(), wasm).map_err(|error| anyhow::anyhow!("{error:#}"))?;
    let mut linker = Linker::new(caller.engine());
    super::link(&mut linker, state, wasi).map_err(|error| anyhow::anyhow!("{error:#}"))?;
    linker
        .instantiate(caller, &module)
        .map_err(|error| anyhow::anyhow!("{error:#}"))
}

fn unlinked<T>(
    caller: &mut Caller<'_, T>,
    chars: &GuestArray,
    error: impl std::fmt::Display,
) -> Result<Outcome> {
    let detail = char_array(caller, chars, error.to_string().encode_utf16())?;
    Ok((0, 0, dynamic_class::UNLINKED, Some(detail)))
}

fn invocation_failure<T>(
    caller: &mut Caller<'_, T>,
    image: Instance,
    chars: &GuestArray,
    error: wasmtime::Error,
    status: i32,
) -> Result<Outcome> {
    if !error.is::<ThrownException>() {
        return unlinked(caller, chars, error);
    }
    let thrown = caller
        .as_context_mut()
        .take_pending_exception()
        .context("missing runtime-defined Java exception")?;
    let value = thrown.field(&mut *caller, 0)?;
    let value = value
        .anyref()
        .flatten()
        .context("missing runtime-defined Java throwable")?;
    let object = value
        .as_struct(&*caller)?
        .context("invalid Java throwable")?;
    let detail = object.payload_field(&mut *caller, 2)?;
    let detail = string_units(caller, detail)?
        .map(|text| char_array(&mut *caller, chars, text))
        .transpose()?;
    let classify: TypedFunc<Option<Rooted<EqRef>>, Option<Rooted<EqRef>>> =
        image.get_typed_func(&mut *caller, dynamic_class::THROWABLE_NAME)?;
    let value = value.as_eqref(&mut *caller)?;
    let name = classify
        .call(&mut *caller, value)?
        .context("missing throwable class")?;
    let name = name
        .as_struct(&*caller)?
        .context("invalid throwable class")?
        .payload_field(&mut *caller, 2)?;
    let name = string_units(caller, name)?.map(|name| String::from_utf16_lossy(&name));
    let kind = dynamic_class::EXCEPTION_CLASSES
        .iter()
        .position(|&candidate| name.as_deref() == Some(candidate))
        .unwrap_or(0);
    Ok((0, 0, status + kind as i32, detail))
}

fn string_units<T>(caller: &mut Caller<'_, T>, value: Val) -> Result<Option<Vec<u16>>> {
    let Some(value) = value.anyref().flatten() else {
        return Ok(None);
    };
    let value = value.as_struct(&*caller)?.context("invalid Java string")?;
    let value = value.payload_field(&mut *caller, 0)?;
    let value = value
        .anyref()
        .flatten()
        .context("missing Java string contents")?;
    let value = value
        .as_array(&*caller)?
        .context("invalid Java string contents")?;
    Ok(Some(units(caller, &value)?))
}

fn arguments<T>(
    caller: &mut Caller<'_, T>,
    args: Option<GuestArray>,
    parameters: &[u8],
) -> Result<Option<Vec<Val>>> {
    let args: Vec<_> = match args {
        Some(args) => args.elems(&mut *caller)?.collect(),
        None => Vec::new(),
    };
    if args.len() != parameters.len() {
        return Ok(None);
    }
    if args.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let unbox = caller
        .get_export(dynamic_class::UNBOX_ARGUMENT)
        .and_then(wasmtime::Extern::into_func)
        .context("missing Java argument unboxer")?
        .typed::<Option<Rooted<EqRef>>, i32>(&*caller)?;
    let mut result = Vec::with_capacity(args.len());
    for (value, &target) in args.into_iter().zip(parameters) {
        let Some(value) = value.anyref().flatten() else {
            return Ok(None);
        };
        let reference = value.as_eqref(&mut *caller)?;
        let source = unbox.call(&mut *caller, reference)? as u8;
        let Some(value) = value.as_struct(&*caller)? else {
            return Ok(None);
        };
        if source == 0 {
            return Ok(None);
        }
        let Some(value) = widen(source, target, value.payload_field(&mut *caller, 0)?) else {
            return Ok(None);
        };
        result.push(value);
    }
    Ok(Some(result))
}

fn widen(source: u8, target: u8, value: Val) -> Option<Val> {
    if source == target {
        return Some(value);
    }
    let allowed: &[u8] = match source {
        b'B' => b"SIJFD",
        b'S' | b'C' => b"IJFD",
        b'I' => b"JFD",
        b'J' => b"FD",
        b'F' => b"D",
        _ => b"",
    };
    if !allowed.contains(&target) {
        return None;
    }
    if let Val::F32(value) = value {
        return Some(Val::F64(f64::from(f32::from_bits(value)).to_bits()));
    }
    let integer = match value {
        Val::I32(value) => i64::from(value),
        Val::I64(value) => value,
        _ => unreachable!("primitive integer argument"),
    };
    Some(match target {
        b'S' | b'I' => Val::I32(integer as i32),
        b'J' => Val::I64(integer),
        b'F' => Val::F32((integer as f32).to_bits()),
        b'D' => Val::F64((integer as f64).to_bits()),
        _ => unreachable!("primitive widening target"),
    })
}

fn prepare(
    bytes: Vec<u8>,
    requested: Option<&str>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
) -> std::result::Result<Class, (i32, String)> {
    if let Some(name) = requested {
        if name.starts_with("java.") {
            let package = name.rsplit_once('.').map_or("java", |(parent, _)| parent);
            return Err((
                dynamic_class::PROHIBITED,
                format!("Prohibited package name: {package}"),
            ));
        }
        if name.contains('/') || name.starts_with('[') {
            return Err((dynamic_class::WRONG_NAME, format!("IllegalName: {name}")));
        }
    }
    if let [
        0xca,
        0xfe,
        0xba,
        0xbe,
        minor_a,
        minor_b,
        major_a,
        major_b,
        ..,
    ] = bytes.as_slice()
    {
        let major = u16::from_be_bytes([*major_a, *major_b]);
        let minor = u16::from_be_bytes([*minor_a, *minor_b]);
        let last = target.release() + 44;
        if !(45..=last).contains(&major)
            || major >= 56 && minor != 0 && !(preview && major == last && minor == u16::MAX)
        {
            return Err((
                dynamic_class::VERSION,
                format!("Unsupported class file version {major}.{minor}"),
            ));
        }
    }
    let class = Class::read(bytes, target, preview, remap)
        .map_err(|error| (dynamic_class::FORMAT, error.to_string()))?;
    if class.name().starts_with("java/") {
        let package = class
            .name()
            .rsplit_once('/')
            .map_or("java", |(parent, _)| parent);
        return Err((
            dynamic_class::PROHIBITED,
            format!("Prohibited package name: {}", package.replace('/', ".")),
        ));
    }
    if let Some(requested) = requested
        && class.name() != requested.replace('.', "/")
    {
        return Err((
            dynamic_class::WRONG_NAME,
            format!(
                "{} (wrong name: {})",
                requested.replace('.', "/"),
                class.name()
            ),
        ));
    }
    Ok(class)
}
