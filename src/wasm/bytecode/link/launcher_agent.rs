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
        return Ok(Resolution::Ready(Some(command::Agent {
            initialize: linker.initialize(owner),
            function,
            instrumentation,
            discard: !method.descriptor.ends_with(")V"),
        })));
    }
    Ok(absent())
}
