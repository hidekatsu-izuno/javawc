//! Link a Java method reference when its class becomes available at runtime.

use javawc::wasm::dynamic_class::{self, CompileEntry, Invocation, InvocationKind};
use wasmtime::{
    Caller, ExternType, Func, Instance, Linker, Module, Result, StoreContextMut, error::Context,
};

use super::{
    super::{Runtime, WasiAccess, array_classes},
    instantiate_image, linkage,
    public_methods::structure,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) struct Key {
    index: u16,
    kind: InvocationKind,
    actual: Option<i32>,
    synthetic: bool,
}

pub(super) fn bind<T: 'static>(
    mut store: StoreContextMut<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    linker: &mut Linker<T>,
    module: &Module,
) -> Result<()> {
    for import in module
        .imports()
        .filter(|import| import.module() == dynamic_class::INVOCATION_MODULE)
    {
        if linker.try_get_by_import(&mut store, &import)?.is_some() {
            continue;
        }
        let ExternType::Func(ty) = import.ty() else {
            return Err(wasmtime::format_err!("invalid symbolic invocation import"));
        };
        let kind = import
            .name()
            .split_once('/')
            .and_then(|(kind, _)| InvocationKind::from_name(kind))
            .context("invalid symbolic invocation opcode")?;
        let body = Func::new(&mut store, ty, move |mut caller, args, results| {
            let (operands, [source, symbol, index]) = args
                .split_last_chunk()
                .context("missing symbolic invocation operands")?;
            let source =
                structure(&caller, *source)?.context("missing invocation caller mirror")?;
            let symbol = structure(&caller, *symbol)?.context("missing symbolic method class")?;
            let index = u16::try_from(index.unwrap_i32())
                .ok()
                .filter(|&index| index != 0)
                .context("invalid method constant index")?;
            let owner = linkage::linkage_id(&mut caller, state, source)?
                .context("missing invocation caller class identity")?;
            let symbolic = linkage::linkage_id(&mut caller, state, symbol)?
                .context("missing symbolic method class identity")?;
            let (actual, synthetic) = if kind.is_static() {
                (None, false)
            } else {
                let operand = *operands.first().context("missing invocation receiver")?;
                if let Some(object) = structure(&caller, operand)? {
                    if let Some(classify) = array_classes::object_classifier(&mut caller) {
                        array_classes::record_transfer(&mut caller, state, classify, &operand)?;
                    }
                    let actual = linkage::receiver_id(&mut caller, state, object)?;
                    let synthetic = actual.is_none()
                        && array_classes::has_synthetic_dispatch(&mut caller, state, object)?;
                    wasmtime::ensure!(
                        actual.is_some() || synthetic,
                        "missing invocation receiver class identity"
                    );
                    (actual, synthetic)
                } else {
                    (None, false)
                }
            };
            let key = Key {
                index,
                kind,
                actual,
                synthetic,
            };
            let (image, entry) = adapter(&mut caller, state, wasi, owner, symbolic, key)?;
            array_classes::call(&mut caller, state, image, entry, operands, results)
        });
        linker.define(&store, import.module(), import.name(), body)?;
    }
    Ok(())
}

fn adapter<T: 'static>(
    caller: &mut Caller<'_, T>,
    state: fn(&mut T) -> &mut Runtime,
    wasi: WasiAccess<T>,
    owner: i32,
    symbolic: i32,
    key: Key,
) -> Result<(Instance, Func)> {
    let definition = state(caller.data_mut())
        .defined_classes
        .classes
        .get_mut(&owner)
        .context("missing invocation caller class")?;
    if let Some(entry) = definition.invocations.get(&key) {
        return entry.context("recursive compilation of a symbolic method invocation");
    }
    let class = definition.class.clone();
    let (_, name, descriptor, interface) = class
        .method_symbol(key.index)
        .map_err(|error| wasmtime::format_err!("{error:#}"))?;
    definition.invocations.insert(key, None);
    let result = (|| {
        let invocation = Invocation {
            kind: key.kind,
            symbolic,
            actual: key.actual,
            synthetic: key.synthetic,
            name: &name,
            descriptor: &descriptor,
            interface,
        };
        let wasm = linkage::compile(
            caller,
            state,
            &class,
            owner,
            CompileEntry::Invocation(invocation),
        )
        .map_err(|error| wasmtime::format_err!("{error:#}"))?;
        let image = instantiate_image(caller, state, wasi, &wasm)
            .map_err(|error| wasmtime::format_err!("{error:#}"))?;
        let entry = image
            .get_func(&mut *caller, dynamic_class::INVOCATION_ENTRY)
            .context("missing invocation adapter export")?;
        Ok((image, entry))
    })();
    let cache = &mut state(caller.data_mut())
        .defined_classes
        .classes
        .get_mut(&owner)
        .context("missing invocation caller class after linking")?
        .invocations;
    match result {
        Ok(entry) => {
            cache.insert(key, Some(entry));
            Ok(entry)
        }
        Err(error) => {
            cache.remove(&key);
            Err(error)
        }
    }
}
