//! Executable JAR agents are looked up by the system class loader before
//! main-class lookup. Only the manifest of the entry JAR participates.
use super::super::{language, signature_resolution::signature_failure};
use super::*;

pub(super) enum Resolution {
    Ready(Option<command::Agent>),
    Failure(String),
}

pub(super) fn resolve<R: Read + Seek>(
    name: Option<&str>,
    linker: &mut Linker<R>,
) -> Result<Resolution> {
    let Some(name) = name else {
        return Ok(Resolution::Ready(None));
    };
    let interface = linker
        .classes
        .load_builtin(language::instrumentation::INTERFACE);
    if !linker.classes.system_type_available(interface) {
        return Ok(Resolution::Ready(None));
    }
    let binary = linker
        .classes
        .canonical_archive_name(name.replace('.', "/"));
    if linker.classes.system_loader().is_some() {
        // The configured loader can supply an agent that is absent from the
        // archive or whose entry point differs from the archive declaration.
        linker.agent_classes = Some(language::instrumentation::loaded::Registry::new(linker)?);
        let name = binary.replace('/', ".");
        return Ok(Resolution::Ready(Some(command::Agent::Custom {
            name: concat::word(&name, linker),
            access_error: concat::word(
                &format!("method {name}.agentmain must be declared public"), linker,
            ),
        })));
    }
    let failure = |description: String| {
        Resolution::Failure(format!(
            "Exception in thread \"main\" {description}\nerror loading java agent {name}\n"
        ))
    };
    let missing = || failure(format!("java.lang.ClassNotFoundException: {name}"));
    let owner = match linker.classes.load(&binary) {
        Ok(id) => id,
        Err(error) if error.downcast_ref::<LinkageFailure>().is_some() => return Ok(missing()),
        Err(error) => return Err(error),
    };
    if linker.classes.separate_application_loader() && !linker.classes.launcher_class(&binary) {
        return Ok(missing());
    }
    let absent = || {
        failure(format!(
            "java.lang.NoSuchMethodException: {name}.agentmain(java.lang.String,java.lang.instrument.Instrumentation)"
        ))
    };
    let Some(file) = linker.classes.file(owner) else {
        return Ok(absent());
    };
    // getDeclaredMethod resolves all method signatures before it selects an overload.
    for method in &file.methods {
        if !method.name.starts_with('<')
            && let Some(error) = signature_failure(&mut linker.classes, method)?
        {
            return Ok(failure(format!(
                "java.lang.NoClassDefFoundError: {}",
                error.detail
            )));
        }
    }
    for (params, instrumented) in [
        (
            "(Ljava/lang/String;Ljava/lang/instrument/Instrumentation;)",
            true,
        ),
        ("(Ljava/lang/String;)", false),
    ] {
        let Some(method) = file
            .methods
            .iter()
            .find(|m| m.name == "agentmain" && m.descriptor.starts_with(params))
        else {
            continue;
        };
        if method.access & PUBLIC == 0 {
            return Ok(failure(format!(
                "java.lang.IllegalAccessException: method {name}.agentmain must be declared public"
            )));
        }
        let is_static = method.access & STATIC != 0;
        let instrumentation = (instrumented && is_static)
            .then(|| linker.builtin_instance(language::instrumentation::IMPLEMENTATION));
        if instrumentation.is_some() {
            linker.agent_classes = Some(language::instrumentation::loaded::Registry::new(linker)?);
        }
        let function = is_static.then(|| {
            linker.request(Task::Method(MethodRef {
                class: binary,
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
            }))
        });
        return Ok(Resolution::Ready(Some(command::Agent::Linked {
            initialize: linker.initialize(owner),
            function,
            instrumentation,
            discard: !method.descriptor.ends_with(")V"),
        })));
    }
    Ok(absent())
}

// An archive subclass cannot reuse its compiled layout when a parent loader
// supplies a different superclass or interface. Resolve direct parents first,
// then use the ordinary defineClass path with the archive's protection domain.
pub(super) fn relink_child<R: Read + Seek>(
    class: u32,
    loader: u32,
    name: u32,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let Some(key) = linker.classes.archive_key(class) else {
        return Ok(vec![]);
    };
    let parents: Vec<_> = linker
        .classes
        .parent(class)
        .into_iter()
        .chain(linker.classes.interfaces(class).iter().copied())
        .filter(|&parent| linker.agent_searchable(parent))
        .collect();
    if parents.is_empty() {
        return Ok(vec![]);
    }
    let mirror = linker.builtin_instance(Builtin::Class);
    let mut code = vec![W::Block(BlockType::Empty), W::Block(BlockType::Empty)];
    for parent in parents {
        code.extend([
            W::Call(linker.lookup_mirror(parent).1),
            W::RefCastNonNull(HeapType::Concrete(mirror)),
            W::StructGet {
                struct_type_index: mirror,
                field_index: dynamic_class::MIRROR_ID,
            },
            W::I32Const(linker.classes.mirror_id(parent)),
            W::I32Ne,
            W::BrIf(0),
        ]);
    }
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let key = concat::word(&dynamic_class::binding_member(&key), linker);
    let owner = linker.classes.load_builtin(Builtin::ClassLoader);
    let define = linker
        .special_call(
            owner,
            &MethodRef {
                class: Builtin::ClassLoader.name().into(),
                name: "defineClass".into(),
                descriptor:
                    "(Ljava/lang/String;[BIILjava/security/ProtectionDomain;)Ljava/lang/Class;"
                        .into(),
            },
            false,
        )?
        .0;
    code.extend([
        W::Br(1),
        W::End,
        W::Call(loader),
        W::Call(name),
        W::Call(key),
        W::RefCastNonNull(HeapType::Concrete(string)),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::ArrayNewFixed {
            array_type_index: bytes,
            array_size: 0,
        },
        W::Call(linker.import(Import::ReadArchiveDefinition)),
        W::LocalTee(0),
        W::I32Const(0),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(bytes)),
        W::ArrayLen,
        W::Call(linker.protection_domain(class)?),
        W::Call(define),
        W::Return,
        W::End,
    ]);
    Ok(code)
}
