//! Define proxy classes for interface lists discovered after archive linking.

use javawc::wasm::dynamic_class::{
    self, CompileEntry, HIDDEN_CLASS_KIND, INTERFACE_ACCESS, MIRROR_FLAGS, MIRROR_ID, MIRROR_KIND,
    MIRROR_LOADER, MIRROR_MODIFIERS, MIRROR_MODULE, MIRROR_NAME, PUBLIC_ACCESS, ProxyInterface,
    ProxyRejection as Reason, RuntimeProxy, SEALED_CLASS_KIND,
};
use wasmtime::{
    AnyRef, Caller, EqRef, Func, Instance, Linker, Result, Rooted, Val, error::Context,
};

use super::{
    super::{Runtime, WasiAccess, array_classes},
    GuestArray, Import, MODULE, Object, Payload, instantiate_image, linkage,
    public_methods::structure,
    string_units,
};

type Reference = Option<Rooted<AnyRef>>;

enum Rejection {
    Argument,
    Access,
    Interface(Reason, Object, Reference),
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CreateRuntimeProxy.name(),
        move |mut caller: Caller<'_, T>,
              loader: Option<Rooted<EqRef>>,
              interfaces: GuestArray,
              handler: Option<Rooted<EqRef>>,
              create: i32,
              release: i32,
              visible: Option<Func>,
              module: Option<Func>,
              invalid: Option<Func>| {
            let loader = loader.map(|loader| loader.to_anyref());
            let handler = handler.map(|handler| handler.to_anyref());
            let interfaces = interfaces.elems(&mut caller)?.collect::<Vec<_>>();
            let Some((interfaces, mirrors)) = interface_mirrors(&caller, &interfaces)? else {
                return reject(&mut caller, invalid, Rejection::Argument);
            };
            if let Some((image, factory)) =
                array_classes::runtime_proxy_image(&mut caller, state, loader, &interfaces)?
            {
                return manufacture(
                    &mut caller,
                    state,
                    (image, factory),
                    loader,
                    None,
                    handler,
                    create,
                );
            }
            let visible = visible.context("missing proxy interface visibility check")?;
            let (interfaces, private_interface) =
                match validate(&mut caller, state, loader, &mirrors, visible, release)? {
                    Ok(interfaces) => interfaces,
                    Err(failure) => return reject(&mut caller, invalid, failure),
                };
            let module = if let Some(private) = private_interface {
                private
                    .payload_field(&mut caller, MIRROR_MODULE as usize)?
                    .unwrap_anyref()
                    .copied()
            } else {
                let check = module.context("missing proxy loader module lookup")?;
                let mut result = [Val::AnyRef(None)];
                check.call(&mut caller, &[Val::AnyRef(loader)], &mut result)?;
                result[0].unwrap_anyref().copied()
            };
            let ordinal = array_classes::runtime_proxy_ordinal(&mut caller, state)?;
            let proxy = RuntimeProxy {
                interfaces: &interfaces,
                ordinal,
            };
            let image = compile(&mut caller, state, wasi, release, proxy)?;
            if let Some(hidden) = invisible_signature_type(&mut caller, image.0, loader, visible)? {
                return reject(
                    &mut caller,
                    invalid,
                    Rejection::Interface(Reason::Invisible, hidden, loader),
                );
            }
            if let Some(private) = private_interface
                && let Some(index) = super::proxy_modules::denied_interface(
                    &mut caller,
                    state,
                    private,
                    mirrors
                        .iter()
                        .map(|mirror| Val::AnyRef(Some(mirror.to_anyref())))
                        .collect(),
                    release,
                )?
            {
                return reject(
                    &mut caller,
                    invalid,
                    Rejection::Interface(
                        Reason::ModuleAccess,
                        mirrors[index],
                        Some(private.to_anyref()),
                    ),
                );
            }
            let class = manufacture(&mut caller, state, image, loader, module, None, 0)?;
            let image = array_classes::remember_runtime_proxy(&mut caller, state, class, image)?;
            if create != 0 {
                manufacture(&mut caller, state, image, loader, module, handler, create)
            } else {
                Ok(class)
            }
        },
    )?;
    Ok(())
}

fn invisible_signature_type<T>(
    caller: &mut Caller<'_, T>,
    image: Instance,
    loader: Reference,
    visible: Func,
) -> Result<Option<Object>> {
    let Some(types) = image.get_func(&mut *caller, dynamic_class::RUNTIME_PROXY_TYPES) else {
        return Ok(None);
    };
    let mut result = [Val::AnyRef(None)];
    types.call(&mut *caller, &[], &mut result)?;
    let types = result[0]
        .unwrap_anyref()
        .context("missing proxy signature types")?
        .as_array(&*caller)?
        .context("invalid proxy signature types")?;
    let types: Vec<_> = types.elems(&mut *caller)?.collect();
    for class in types {
        visible.call(&mut *caller, &[Val::AnyRef(loader), class], &mut result)?;
        if result[0].unwrap_i32() == 0 {
            return Ok(Some(
                structure(caller, class)?.context("invalid proxy signature mirror")?,
            ));
        }
    }
    Ok(None)
}

fn interface_mirrors<T>(
    caller: &Caller<'_, T>,
    values: &[Val],
) -> Result<Option<(Vec<Rooted<AnyRef>>, Vec<Object>)>> {
    if values.len() > u16::MAX as usize {
        return Ok(None);
    }
    let mut interfaces = Vec::with_capacity(values.len());
    let mut mirrors = Vec::with_capacity(values.len());
    for &value in values {
        let Some(class) = structure(caller, value)? else {
            return Ok(None);
        };
        mirrors.push(class);
        interfaces.push(class.to_anyref());
    }
    Ok(Some((interfaces, mirrors)))
}

fn validate<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    loader: Reference,
    mirrors: &[Object],
    visible: Func,
    release: i32,
) -> Result<std::result::Result<(Vec<ProxyInterface>, Option<Object>), Rejection>> {
    let mut interfaces = Vec::with_capacity(mirrors.len());
    let mut private_package: Option<(String, Object)> = None;
    let mut inaccessible = false;
    for (index, &mirror) in mirrors.iter().enumerate() {
        let flags = mirror
            .payload_field(&mut *caller, MIRROR_FLAGS as usize)?
            .unwrap_i32();
        let kind = mirror
            .payload_field(&mut *caller, MIRROR_KIND as usize)?
            .unwrap_i32();
        let reject_interface = |reason| Ok(Err(Rejection::Interface(reason, mirror, loader)));
        if release >= 17 {
            if flags & i32::from(INTERFACE_ACCESS) == 0 {
                return reject_interface(Reason::NotInterface);
            }
            if kind & HIDDEN_CLASS_KIND != 0 {
                return reject_interface(Reason::Hidden);
            }
            if kind & SEALED_CLASS_KIND != 0 {
                return reject_interface(Reason::Sealed);
            }
        } else if mirror
            .payload_field(&mut *caller, MIRROR_ID as usize)?
            .unwrap_i32()
            < 0
        {
            // The older factories try to load the primitive by name first.
            return reject_interface(Reason::Invisible);
        }
        let mut allowed = [Val::I32(0)];
        visible.call(
            &mut *caller,
            &[Val::AnyRef(loader), Val::AnyRef(Some(mirror.to_anyref()))],
            &mut allowed,
        )?;
        if allowed[0].unwrap_i32() == 0 {
            return reject_interface(Reason::Invisible);
        }
        if flags & i32::from(INTERFACE_ACCESS) == 0 {
            return reject_interface(Reason::NotInterface);
        }
        for previous in &mirrors[..index] {
            if Rooted::ref_eq(&*caller, previous, &mirror)? {
                return reject_interface(Reason::Duplicate);
            }
        }
        let name = mirror.payload_field(&mut *caller, MIRROR_NAME as usize)?;
        let name = string_units(caller, name)?.context("missing proxy interface name")?;
        let name = String::from_utf16_lossy(&name);
        let modifiers = mirror
            .payload_field(&mut *caller, MIRROR_MODIFIERS as usize)?
            .unwrap_i32();
        if modifiers & i32::from(PUBLIC_ACCESS) == 0 {
            let defining_loader = mirror
                .payload_field(&mut *caller, MIRROR_LOADER as usize)?
                .unwrap_anyref()
                .copied();
            if !same(caller, loader, defining_loader)? {
                if release >= 9 {
                    return reject_interface(Reason::PrivateLoader);
                }
                // Java 8 leaves cross-loader access to the VM when defining
                // the generated class. Nested protected interfaces can carry ACC_PUBLIC.
                inaccessible |= flags & i32::from(PUBLIC_ACCESS) == 0;
            }
            let package = name.rsplit_once('.').map_or("", |(package, _)| package);
            if let Some((known_package, known_interface)) = &private_package {
                if package != known_package
                    || !super::proxy_modules::same_class_module(caller, mirror, *known_interface)?
                {
                    return reject_interface(Reason::PrivatePackage);
                }
            } else {
                private_package = Some((package.into(), mirror));
            }
        }
        interfaces.push(
            if let Some(id) = linkage::linkage_id(caller, state, mirror)? {
                ProxyInterface::Linked(id)
            } else {
                ProxyInterface::Builtin(name.replace('.', "/"))
            },
        );
    }
    if inaccessible {
        return Ok(Err(Rejection::Access));
    }
    Ok(Ok((
        interfaces,
        private_package.map(|(_, interface)| interface),
    )))
}

fn same<T>(caller: &Caller<'_, T>, left: Reference, right: Reference) -> Result<bool> {
    match (left, right) {
        (None, None) => Ok(true),
        (Some(left), Some(right)) => Rooted::ref_eq(caller, &left, &right),
        _ => Ok(false),
    }
}

fn compile<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    release: i32,
    proxy: RuntimeProxy<'_>,
) -> Result<(Instance, Func)> {
    let id = proxy
        .interfaces
        .iter()
        .find_map(|interface| match interface {
            ProxyInterface::Linked(id) => Some(*id),
            ProxyInterface::Builtin(_) => None,
        });
    let wasm = if let Some(id) = id {
        let class = state(caller.data_mut()).defined_classes.classes[&id]
            .class
            .clone();
        linkage::compile(caller, state, &class, id, CompileEntry::Proxy(proxy))
    } else {
        let release = release.to_string().parse().map_err(wasmtime::Error::msg)?;
        dynamic_class::compile_builtin_proxy(release, proxy)
    }
    .map_err(|error| wasmtime::format_err!("{error:#}"))?;
    let image = instantiate_image(caller, state, wasi, &wasm)
        .map_err(|error| wasmtime::format_err!("{error:#}"))?;
    let factory = image
        .get_func(caller, dynamic_class::RUNTIME_PROXY_FACTORY)
        .context("missing runtime proxy factory")?;
    Ok((image, factory))
}

fn manufacture<T>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    (image, factory): (Instance, Func),
    loader: Reference,
    module: Reference,
    handler: Reference,
    create: i32,
) -> Result<Object> {
    let mut result = [Val::AnyRef(None)];
    array_classes::call(
        caller,
        state,
        image,
        factory,
        &[
            Val::AnyRef(loader),
            Val::AnyRef(module),
            Val::AnyRef(handler),
            Val::I32(create),
        ],
        &mut result,
    )?;
    structure(caller, result[0])?.context("missing generated proxy")
}

fn reject<T>(
    caller: &mut Caller<'_, T>,
    invalid: Option<Func>,
    failure: Rejection,
) -> Result<Object> {
    let invalid = invalid.context("missing invalid proxy exception handler")?;
    if invalid.ty(&*caller).params().len() == 3 {
        let (reason, class, loader) = match failure {
            Rejection::Argument => (Reason::Argument, None, None),
            Rejection::Access => (Reason::Access, None, None),
            Rejection::Interface(reason, class, loader) => {
                (reason, Some(class.to_anyref()), loader)
            }
        };
        invalid.call(
            caller,
            &[
                Val::I32(reason as i32),
                Val::AnyRef(class),
                Val::AnyRef(loader),
            ],
            &mut [],
        )?;
    } else if let Ok(callback) = invalid.typed::<i32, ()>(&*caller) {
        callback.call(caller, i32::from(matches!(failure, Rejection::Access)))?;
    } else {
        invalid.call(caller, &[], &mut [])?;
    }
    Err(wasmtime::format_err!(
        "invalid proxy exception handler returned"
    ))
}
