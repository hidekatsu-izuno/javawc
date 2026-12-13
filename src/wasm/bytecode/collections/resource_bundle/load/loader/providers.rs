//! Named modules discover a service named <package>.spi.<simple name>Provider.
use super::*;
use crate::wasm::bytecode::services;
use std::collections::BTreeSet;

const SERVICE_LOADER: u32 = 1;
const LOCAL_PROVIDER: u32 = 2;
const PROVIDER: Builtin = Builtin::Collections(BundleProvider);

pub(super) fn search<R: Read + Seek>(
    target: usize,
    caller: Option<usize>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let modules = linker.classes.archive_modules();
    let target_name = modules[&target].name.clone();
    let mut services = BTreeSet::new();
    for module in modules.values() {
        for (service, _) in &module.provides {
            let allows =
                |unit: usize| modules[&unit].automatic || modules[&unit].uses.contains(service);
            if allows(target) && caller.is_none_or(allows) {
                services.insert(service.clone());
            }
        }
    }
    let state = linker.builtin_instance(FAILURE);
    for name in services {
        let Some((package, simple)) = name
            .strip_suffix("Provider")
            .and_then(|s| s.rsplit_once("/spi/"))
        else {
            continue;
        };
        if simple.is_empty() || simple.contains('/') {
            continue;
        }
        let Ok(service) = linker.classes.load(&name) else {
            continue;
        };
        let provider = linker.classes.load_builtin(PROVIDER);
        if !linker.classes.is_assignable(service, provider) {
            continue;
        }
        if let Some(owner) = linker.classes.archive_module(service) {
            let module = &linker.classes.archive_modules()[&owner].name;
            let exported = |unit: Option<usize>| {
                let recipient = unit.map(|i| linker.classes.archive_modules()[&i].name.as_str());
                linker.classes.module_package_access(
                    module,
                    &format!("{}.spi", package.replace('/', ".")),
                    recipient,
                    false,
                )
            };
            if !exported(Some(target)) || !exported(caller) {
                continue;
            }
        }
        let base = format!("{}.{simple}", package.replace('/', "."));
        code.extend([
            W::LocalGet(BASE_NAME_ARG),
            W::Call(concat::word(&base, linker)),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
        ]);
        // Share provider instances across all candidates and the fallback locale
        // of this request. Cached bundles outlive the request's ServiceLoader.
        code.extend(get(state, SERVICE_LOADER, STATE));
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(STATE),
            cast(state),
        ]);
        services::module_loader(service, CLASS, linker, code);
        code.extend([set(state, SERVICE_LOADER), W::End]);
        code.extend(get(state, SERVICE_LOADER, STATE));
        let loader = Builtin::Services(services::Class::Loader);
        let iterator = Builtin::Collections(Iterator);
        code.extend([
            W::Call(virtual_call(
                loader,
                "iterator",
                "()Ljava/util/Iterator;",
                linker,
            )?),
            W::LocalSet(STREAM),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(STREAM),
            W::Call(virtual_call(iterator, "hasNext", "()Z", linker)?),
            W::I32Eqz,
            W::BrIf(1),
        ]);
        exceptions::open_catch(code);
        code.extend([
            W::LocalGet(STREAM),
            W::Call(virtual_call(
                iterator,
                "next",
                "()Ljava/lang/Object;",
                linker,
            )?),
            W::LocalTee(CLASS),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                linker,
            )?),
            W::Call(virtual_call(
                Builtin::Class,
                "getModule",
                "()Ljava/lang/Module;",
                linker,
            )?),
            W::Call(linker.boot_module(&target_name)),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(STATE),
            cast(state),
            W::I32Const(1),
            set(state, LOCAL_PROVIDER),
            W::End,
            W::LocalGet(CLASS),
            W::LocalGet(BASE_NAME_ARG),
            W::LocalGet(LOCALE_ARG),
            W::Call(virtual_call(
                PROVIDER,
                "getBundle",
                "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/ResourceBundle;",
                linker,
            )?),
            W::LocalTee(FOUND),
            W::RefIsNull,
            W::BrIf(2),
            W::Br(5),
        ]);
        exceptions::close_catch(code);
        code.push(W::LocalTee(CAUGHT));
        let configuration = linker.exception(Builtin::ServiceConfigurationError);
        linker.type_test(configuration, code);
        code.extend([
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(CAUGHT),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(STATE),
            cast(state),
            W::LocalGet(CAUGHT),
            set(state, 0),
            W::Br(0),
            W::End,
            W::End,
        ]);
        // A module providing its own bundles must not fall through to files.
        code.extend(get(state, LOCAL_PROVIDER, STATE));
        code.extend([W::BrIf(1), W::End]);
    }
    Ok(())
}
