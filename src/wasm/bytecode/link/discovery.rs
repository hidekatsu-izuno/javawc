//! Execute build-compatible discovery callbacks before resolving the WAR injection graph.
//! The temporary Wasm module has no application state in common with the deployed WAR.
mod enhancement;
use super::*;
use crate::java::{classfile::AnnotationValue, services::configuration_lines};
use crate::wasm::bytecode::cdi;

const PORTABLE: &str = "jakarta.enterprise.inject.spi.Extension";
const SKIP_PORTABLE: &str =
    "Ljakarta/enterprise/inject/build/compatible/spi/SkipIfPortableExtensionPresent;";
const SERVICE: &str = "jakarta.enterprise.inject.build.compatible.spi.BuildCompatibleExtension";
const ENHANCEMENT: &str = "Ljakarta/enterprise/inject/build/compatible/spi/Enhancement;";
const REGISTRATION: &str = "Ljakarta/enterprise/inject/build/compatible/spi/Registration;";
const SYNTHESIS: &str = "Ljakarta/enterprise/inject/build/compatible/spi/Synthesis;";
const VALIDATION: &str = "Ljakarta/enterprise/inject/build/compatible/spi/Validation;";
const DISCOVERY: &str = "Ljakarta/enterprise/inject/build/compatible/spi/Discovery;";

#[derive(Default)]
pub(super) struct Pending {
    portable: Vec<String>,
    lifecycle: Option<discovery_vm::Validation>,
    registrations: Vec<(cdi::Class, Vec<String>)>,
}

impl From<deployment::injection::RegistrationBean> for discovery_vm::Bean {
    fn from(b: deployment::injection::RegistrationBean) -> Self {
        Self {
            declaring: b.declaring,
            access: b.access,
            producer: b.producer,
            scope: b.scope,
            normal: b.normal,
            name: b.name,
            alternative: b.alternative,
            priority: b.priority,
            synthetic: false,
            observer: None,
            interceptor: None,
        }
    }
}

impl Pending {
    pub(super) fn register<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<Option<discovery_vm::Validation>> {
        if !self.portable.is_empty() {
            let service = linker.classes.load(&PORTABLE.replace('.', "/"))?;
            for name in self.portable {
                let name = linker.classes.canonical_archive_name(name);
                let class = linker
                    .classes
                    .load(&name)
                    .with_context(|| format!("missing CDI extension {name}"))?;
                ensure!(
                    linker.classes.is_assignable(class, service)
                        && linker.classes.access(class) & (ABSTRACT | INTERFACE) == 0,
                    "invalid CDI portable extension {name}"
                );
                let file = linker
                    .classes
                    .file(class)
                    .context("CDI extension must be in the deployment")?;
                ensure!(
                    file.methods
                        .iter()
                        .any(|m| m.name == CONSTRUCTOR && m.descriptor == "()V"),
                    "missing zero-argument constructor for CDI extension {name}"
                );
                linker.allocate(class, &name)?;
                let init = MethodRef {
                    class: name,
                    name: CONSTRUCTOR.into(),
                    descriptor: "()V".into(),
                };
                let constructor = linker
                    .construct(class, &init, class, class)?
                    .context("missing CDI extension constructor")?;
                let global = linker.global(Value::Ref(class));
                linker
                    .bean_discovery
                    .extensions
                    .push((class, global, constructor));
            }
            deployment::injection::event::prepare_extensions(linker)?;
        }
        let Some(mut lifecycle) = self.lifecycle else {
            return Ok(None);
        };
        let mut lists = Vec::new();
        for (subject, types) in &self.registrations {
            let entries = match subject {
                cdi::Class::BuildBeanInfo | cdi::Class::BuildInterceptorInfo => {
                    let mut entries = Vec::new();
                    if *subject == cdi::Class::BuildBeanInfo {
                        entries.extend(
                            deployment::injection::registration_beans(linker, types)?
                                .into_iter()
                                .map(discovery_vm::Bean::from),
                        );
                    }
                    for (bean, mask, bindings) in
                        deployment::injection::registration_interceptors(linker, types)?
                    {
                        entries.push(discovery_vm::Bean {
                            interceptor: Some((mask, bindings)),
                            ..bean.into()
                        });
                    }
                    entries
                }
                cdi::Class::BuildObserverInfo => {
                    deployment::injection::registration_observers(linker, types)?
                        .into_iter()
                        .map(|(bean, o)| discovery_vm::Bean {
                            observer: Some(discovery_vm::Observer {
                                method: o.method,
                                parameters: o.parameters,
                                position: o.position,
                                event: o.event,
                                access: o.access,
                                asynchronous: o.asynchronous,
                                conditional: o.conditional,
                                priority: o.priority,
                                transaction: o.transaction,
                                parameterized: o.parameterized,
                            }),
                            ..bean.into()
                        })
                        .collect()
                }
                _ => unreachable!(),
            };
            lists.push(entries);
        }
        lifecycle
            .register(lists)
            .context("executing CDI @Registration")?;
        let added = lifecycle.synthesize().context("executing CDI @Synthesis")?;
        if !added.is_empty() {
            use deployment::injection::synthetic;
            let mut observers = vec![];
            for bean in added {
                if bean.observer {
                    use deployment::injection::event;
                    let event = linker.classes.load(&bean.class.replace('.', "/"))?;
                    let callback = linker.classes.load(&bean.creator.replace('.', "/"))?;
                    let declaring = bean
                        .declaring
                        .context("missing synthetic observer declaring class")?;
                    let owner = linker.classes.load(&declaring.replace('.', "/"))?;
                    let priority = bean.priority.unwrap_or(2500);
                    event::install(
                        linker,
                        event::SyntheticObserver {
                            event,
                            callback,
                            priority,
                            asynchronous: bean.asynchronous,
                            qualifiers: bean.qualifiers,
                            params: bean.params,
                        },
                    )?;
                    observers.push((
                        event,
                        discovery_vm::Bean {
                            synthetic: true,
                            declaring,
                            access: linker.classes.access(owner),
                            producer: None,
                            interceptor: None,
                            scope: String::new(),
                            normal: false,
                            name: None,
                            alternative: false,
                            priority: None,
                            observer: Some(discovery_vm::Observer {
                                method: Default::default(),
                                parameters: vec![],
                                position: 0,
                                event: bean.class,
                                access: linker.classes.access(event),
                                asynchronous: bean.asynchronous,
                                conditional: false,
                                priority,
                                transaction: bean.phase.unwrap_or_else(|| "IN_PROGRESS".into()),
                                parameterized: false,
                            }),
                        },
                    ));
                    continue;
                }
                synthetic::install(
                    linker,
                    synthetic::Definition {
                        class: bean.class,
                        types: bean.types,
                        qualifiers: bean.qualifiers,
                        scope: bean.scope,
                        creator: bean.creator,
                        disposer: bean.disposer,
                        name: bean.name,
                        priority: bean.priority,
                        alternative: bean.alternative,
                        params: bean.params,
                    },
                )?;
            }
            // The second registration round visits only newly added components.
            let mut lists = Vec::new();
            for (subject, types) in self.registrations {
                lists.push(if subject == cdi::Class::BuildBeanInfo {
                    synthetic::registrations(linker, &types)?
                        .into_iter()
                        .map(|bean| discovery_vm::Bean {
                            synthetic: true,
                            ..bean.into()
                        })
                        .collect()
                } else if subject == cdi::Class::BuildObserverInfo {
                    let filters = types
                        .iter()
                        .map(|ty| linker.classes.load(ty))
                        .collect::<Result<Vec<_>>>()?;
                    observers
                        .iter()
                        .filter(|(event, _)| {
                            filters
                                .iter()
                                .any(|&ty| linker.classes.is_assignable(*event, ty))
                        })
                        .map(|(_, info)| info.clone())
                        .collect()
                } else {
                    Vec::new()
                });
            }
            lifecycle
                .register(lists)
                .context("registering synthetic CDI components")?;
        }
        Ok(Some(lifecycle))
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Phase {
    Discovery,
    Enhancement,
    Registration,
    Synthesis,
    Validation,
}

fn service_classes<R: Read + Seek>(
    archive: &mut BinaryArchive<R>,
    service: &str,
    remap: bool,
) -> Result<Vec<String>> {
    let path = format!("META-INF/services/{service}");
    let legacy = path.replace("jakarta.", "javax.");
    if !archive.has_classpath_resource(&path) && !(remap && archive.has_classpath_resource(&legacy))
    {
        return Ok(vec![]);
    }
    let resources = archive.resource_names_with_namespace(remap);
    let mut providers = Vec::new();
    let mut seen = HashSet::new();
    for name in std::iter::once(path).chain(remap.then_some(legacy)) {
        let Some(entries) = resources.get(&name.encode_utf16().collect::<Vec<_>>()) else {
            continue;
        };
        for &entry in &entries.entries {
            let bytes = archive.read_resource(entry)?.0;
            for name in configuration_lines(std::str::from_utf8(&bytes)?) {
                // Weld instantiates portable extensions per registration.
                // Build-compatible callbacks still run once per provider.
                if !name.is_empty() && (service == PORTABLE || seen.insert(name.to_owned())) {
                    providers.push(name.replace('.', "/"));
                }
            }
        }
    }
    Ok(providers)
}

pub(super) fn run<R: Read + Seek>(
    mut archive: BinaryArchive<R>,
    target: JavaVersion,
    preview: bool,
    remap: bool,
) -> Result<(BinaryArchive<R>, discovery_vm::Output, Pending)> {
    let portable = service_classes(&mut archive, PORTABLE, remap)?;
    let providers = service_classes(&mut archive, SERVICE, remap)?;
    if providers.is_empty() {
        return Ok((
            archive,
            discovery_vm::Output::default(),
            Pending {
                portable,
                ..Pending::default()
            },
        ));
    }
    let mut linker = Linker::new(archive, target, preview);
    linker.discovery_image = true;
    linker.classes.remap_servlet_namespace(remap);
    let service = linker.classes.load(&SERVICE.replace('.', "/"))?;
    let mut actions = Vec::new();
    let mut filters = Vec::new();
    let mut code = Vec::new();
    let mut registrations = Vec::new();
    let mut registration = Vec::new();
    let mut synthesis = Vec::new();
    let mut validation = Vec::new();
    let mut locals = Vec::new();
    for provider in providers {
        let class = linker
            .classes
            .load(&provider)
            .with_context(|| format!("missing CDI extension {provider}"))?;
        ensure!(
            linker.classes.is_assignable(class, service)
                && linker.classes.access(class) & (ABSTRACT | INTERFACE) == 0,
            "invalid CDI extension {provider}"
        );
        let file = linker
            .classes
            .file(class)
            .context("CDI extension must be in the deployment")?;
        if !portable.is_empty()
            && file
                .runtime_annotations(|d| d == SKIP_PORTABLE)?
                .iter()
                .any(|a| {
                    matches!(a.elements.get("value"), Some(AnnotationValue::Class(d))
                if portable.iter().any(|name| d == &format!("L{name};")))
                })
        {
            continue;
        }
        let mut instance = None;
        for method in &file.methods {
            let annotations =
                file.runtime_member_annotations(&method.name, &method.descriptor, false)?;
            let enhancement = annotations.iter().find(|a| a.descriptor == ENHANCEMENT);
            let discovery = annotations.iter().any(|a| a.descriptor == DISCOVERY);
            let synthesize = annotations.iter().any(|a| a.descriptor == SYNTHESIS);
            let validate = annotations.iter().any(|a| a.descriptor == VALIDATION);
            let register = annotations.iter().find(|a| a.descriptor == REGISTRATION);
            let mut phases = [
                (discovery, Phase::Discovery, "@Discovery"),
                (enhancement.is_some(), Phase::Enhancement, "@Enhancement"),
                (register.is_some(), Phase::Registration, "@Registration"),
                (synthesize, Phase::Synthesis, "@Synthesis"),
                (validate, Phase::Validation, "@Validation"),
            ]
            .into_iter()
            .filter(|entry| entry.0);
            let Some((_, stage, phase)) = phases.next() else {
                continue;
            };
            ensure!(
                phases.next().is_none(),
                "multiple CDI phases on {provider}.{}",
                method.name
            );
            let mut arguments = Vec::new();
            let parameters = method
                .descriptor
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(")V"))
                .with_context(|| {
                    format!(
                        "CDI {phase} method must return void: {provider}.{}",
                        method.name
                    )
                })?;
            for param in parameters.split_terminator(';') {
                let argument = match param {
                    "Ljakarta/enterprise/inject/build/compatible/spi/ScannedClasses"
                        if discovery =>
                    {
                        cdi::Class::ScannedClasses
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/MetaAnnotations"
                        if discovery =>
                    {
                        cdi::Class::MetaAnnotations
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/InterceptorInfo"
                        if register.is_some() =>
                    {
                        cdi::Class::BuildInterceptorInfo
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/ObserverInfo"
                        if register.is_some() =>
                    {
                        cdi::Class::BuildObserverInfo
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/BeanInfo"
                        if register.is_some() =>
                    {
                        cdi::Class::BuildBeanInfo
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/SyntheticComponents"
                        if synthesize =>
                    {
                        cdi::Class::SyntheticComponents
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/Messages" => {
                        cdi::Class::Messages
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig"
                        if enhancement.is_some() =>
                    {
                        cdi::Class::ClassConfig
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/FieldConfig"
                        if enhancement.is_some() =>
                    {
                        cdi::Class::FieldConfig
                    }
                    "Ljakarta/enterprise/inject/build/compatible/spi/MethodConfig"
                        if enhancement.is_some() =>
                    {
                        cdi::Class::MethodConfig
                    }
                    "Ljakarta/enterprise/lang/model/declarations/ClassInfo"
                        if enhancement.is_some() =>
                    {
                        cdi::Class::BuildClassInfo
                    }
                    "Ljakarta/enterprise/lang/model/declarations/FieldInfo"
                        if enhancement.is_some() =>
                    {
                        cdi::Class::BuildFieldInfo
                    }
                    "Ljakarta/enterprise/lang/model/declarations/MethodInfo"
                        if enhancement.is_some() =>
                    {
                        cdi::Class::BuildMethodInfo
                    }
                    _ => bail!(
                        "unsupported CDI {phase} parameter {param} on {provider}.{}",
                        method.name
                    ),
                };
                arguments.push(argument);
            }
            ensure!(
                method.access & (STATIC | ABSTRACT | NATIVE) == 0,
                "invalid CDI {phase} method {provider}.{}",
                method.name
            );
            let receiver = if let Some(receiver) = instance {
                receiver
            } else {
                // All exported drivers use this same extension instance.
                let receiver = linker.global(Value::Ref(class));
                let init = MethodRef {
                    class: provider.clone(),
                    name: CONSTRUCTOR.into(),
                    descriptor: "()V".into(),
                };
                let constructor = linker
                    .construct(class, &init, class, class)?
                    .context("missing CDI extension constructor")?;
                code.extend([
                    W::Call(linker.initialize(class)),
                    linker.new_object(class),
                    W::GlobalSet(receiver),
                    W::GlobalGet(receiver),
                    W::Call(constructor),
                ]);
                instance = Some(receiver);
                receiver
            };
            let priority = annotations
                .iter()
                .find(|a| a.descriptor == "Ljakarta/annotation/Priority;")
                .and_then(|a| a.elements.get("value"))
                .and_then(|v| {
                    if let AnnotationValue::Integer(n) = v {
                        Some(*n)
                    } else {
                        None
                    }
                })
                .unwrap_or(2500);
            let reference = MethodRef {
                class: provider.clone(),
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
            };
            let filter = if let Some(a) = enhancement {
                let mut configurations = arguments
                    .iter()
                    .copied()
                    .filter(|&v| v != cdi::Class::Messages);
                let subject = configurations.next().with_context(|| {
                    format!("missing enhancement target on {provider}.{}", method.name)
                })?;
                ensure!(
                    configurations.next().is_none(),
                    "multiple enhancement targets on {provider}.{}",
                    method.name
                );
                filters.push(enhancement::Filter::parse(a, subject)?);
                Some(filters.len() - 1)
            } else if let Some(a) = register {
                let mut subjects = arguments
                    .iter()
                    .copied()
                    .filter(|&v| v != cdi::Class::Messages);
                let subject = subjects.next().with_context(|| {
                    format!(
                        "missing CDI @Registration target on {provider}.{}",
                        method.name
                    )
                })?;
                ensure!(
                    subjects.next().is_none(),
                    "multiple CDI @Registration targets on {provider}.{}",
                    method.name
                );
                let Some(AnnotationValue::Array(types)) = a.elements.get("types") else {
                    bail!(
                        "missing CDI @Registration types on {provider}.{}",
                        method.name
                    )
                };
                let types = types
                    .iter()
                    .map(|value| {
                        let AnnotationValue::Class(d) = value else {
                            bail!("invalid CDI @Registration type")
                        };
                        Ok(d.strip_prefix('L')
                            .and_then(|s| s.strip_suffix(';'))
                            .unwrap_or(d)
                            .to_owned())
                    })
                    .collect::<Result<Vec<_>>>()?;
                registrations.push((subject, types));
                Some(registrations.len() - 1)
            } else {
                None
            };
            actions.push((stage, filter, priority, receiver, reference, arguments));
        }
    }
    if actions.is_empty() {
        return Ok((
            linker.classes.into_archive(),
            discovery_vm::Output::default(),
            Pending {
                portable,
                ..Pending::default()
            },
        ));
    }
    let targets = enhancement::targets(&mut linker, &filters)?;
    let handle = locals.len() as u32;
    if !filters.is_empty() {
        locals.push(ValType::I32);
    }
    actions.sort_by_key(|(stage, _, priority, ..)| (*stage, *priority));
    for (stage, filter, _, receiver, method, arguments) in actions {
        let code = match stage {
            Phase::Synthesis => &mut synthesis,
            Phase::Validation => &mut validation,
            Phase::Registration => &mut registration,
            _ => &mut code,
        };
        if let Some(index) = filter {
            code.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::I32Const(index as i32),
                W::Call(linker.import(if stage == Phase::Registration {
                    Import::CdiRegisterNext
                } else {
                    Import::CdiEnhanceNext
                })),
                W::LocalTee(handle),
                W::I32Const(-1),
                W::I32Eq,
                W::BrIf(1),
            ]);
        }
        code.push(W::GlobalGet(receiver));
        for argument in arguments {
            let class = linker.builtin_instance(Builtin::Cdi(argument));
            if argument == cdi::Class::BuildBeanInfo {
                // InterceptorInfo extends BeanInfo even for callbacks accepting all beans.
                let interceptor =
                    linker.builtin_instance(Builtin::Cdi(cdi::Class::BuildInterceptorInfo));
                code.extend([
                    W::LocalGet(handle),
                    W::I32Const(22),
                    W::Call(linker.import(Import::CdiTargetInfo)),
                    W::I32Const(-1),
                    W::I32Eq,
                    W::If(BlockType::Result(
                        crate::wasm::bytecode::exceptions::PAYLOAD,
                    )),
                    W::LocalGet(handle),
                    W::StructNew(class),
                    W::Else,
                    W::LocalGet(handle),
                    W::StructNew(interceptor),
                    W::End,
                ]);
            } else if filter.is_some() && argument != cdi::Class::Messages {
                code.extend([W::LocalGet(handle), W::StructNew(class)]);
            } else if argument == cdi::Class::SyntheticComponents {
                let name = method.class.replace('/', ".");
                code.extend([
                    W::Call(crate::wasm::bytecode::concat::word(&name, &mut linker)),
                    W::StructNew(class),
                ]);
            } else {
                code.push(W::StructNewDefault(class));
            }
        }
        code.push(W::Call(linker.request(Task::Method(method))));
        if filter.is_some() {
            code.extend([W::Br(0), W::End, W::End]);
        }
    }
    code.push(W::End);
    let index = linker.injection_bodies.len();
    linker.injection_bodies.push(Some(Body::new(locals, code)));
    let driver = linker.request(Task::Discovery(index));
    let mut exports = vec![("discover", driver)];
    if !registration.is_empty() {
        registration.push(W::End);
        let index = linker.injection_bodies.len();
        linker
            .injection_bodies
            .push(Some(Body::new([ValType::I32], registration)));
        exports.push(("register", linker.request(Task::Discovery(index))));
    }
    for (name, mut driver) in [("synthesize", synthesis), ("validate", validation)] {
        if !driver.is_empty() {
            driver.push(W::End);
            let index = linker.injection_bodies.len();
            linker.injection_bodies.push(Some(Body::new([], driver)));
            exports.push((name, linker.request(Task::Discovery(index))));
        }
    }
    let (bytes, archive) = emit_with_archive(linker, &exports, &[])?;
    let (output, validation) =
        discovery_vm::prepare(&bytes, targets).context("executing CDI build extensions")?;
    Ok((
        archive,
        output,
        Pending {
            portable,
            lifecycle: validation,
            registrations,
        },
    ))
}

// Keep CDI deployment metadata separate from the annotation tables used by
// Java reflection. A build extension must not rewrite the input class file.
pub(super) fn apply_metadata<R: Read + Seek>(
    linker: &mut Linker<R>,
    registrations: Vec<(String, Vec<String>)>,
    enhanced: Vec<(discovery_vm::Target, Vec<String>)>,
    parameters: Vec<(discovery_vm::Target, usize, Vec<String>)>,
) -> Result<()> {
    fn annotation<R: Read + Seek>(linker: &mut Linker<R>, name: String) -> Result<String> {
        let name = linker
            .classes
            .canonical_archive_name(name.replace('.', "/"));
        let class = linker.classes.load(&name)?;
        ensure!(
            linker.classes.access(class) & crate::java::classfile::ANNOTATION != 0,
            "CDI meta-annotation requires an annotation type: {name}"
        );
        Ok(name)
    }
    for (target, markers) in registrations {
        let name = annotation(linker, target)?;
        for marker in markers {
            let marker = annotation(linker, marker)?;
            linker
                .bean_discovery
                .register_meta(&name, format!("L{marker};"));
        }
    }
    for (target, markers) in enhanced {
        if markers.is_empty() {
            continue;
        }
        let name = linker
            .classes
            .canonical_archive_name(target.class.replace('.', "/"));
        let class = linker.classes.load(&name)?;
        for marker in markers {
            let marker = annotation(linker, marker)?;
            let descriptor = format!("L{marker};");
            if let Some((member, signature)) = &target.member {
                linker.bean_discovery.enhance_member(
                    class,
                    MethodRef {
                        class: linker
                            .classes
                            .canonical_archive_name(target.declaring.replace('.', "/")),
                        name: member.clone(),
                        descriptor: signature.clone(),
                    },
                    descriptor,
                );
            } else {
                linker.bean_discovery.enhance(class, descriptor);
            }
        }
    }
    for (target, index, markers) in parameters {
        if markers.is_empty() {
            continue;
        }
        let class = linker
            .classes
            .canonical_archive_name(target.class.replace('.', "/"));
        let bean = linker.classes.load(&class)?;
        let class = linker
            .classes
            .canonical_archive_name(target.declaring.replace('.', "/"));
        let (name, descriptor) = target
            .member
            .context("parameter without a CDI executable")?;
        let method = MethodRef {
            class,
            name,
            descriptor,
        };
        for marker in markers {
            let marker = annotation(linker, marker)?;
            linker.bean_discovery.enhance_parameter(
                bean,
                method.clone(),
                index,
                format!("L{marker};"),
            );
        }
    }
    Ok(())
}
