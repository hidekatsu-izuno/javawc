//! Resolve disposer methods within their declaring bean before emitting factories.
use super::*;

pub(super) const DISPOSES: &str = "Ljakarta/enterprise/inject/Disposes;";

pub(super) fn resolve<R: Read + Seek>(linker: &mut Linker<R>) -> Result<()> {
    for target in std::mem::take(&mut linker.bean_discovery.cleanup_methods) {
        let owner = linker.classes.load(&target.class)?;
        if linker
            .bean_discovery
            .excluded(owner, linker.classes.archive_unit(owner))
        {
            continue;
        }
        let Some(file) = linker.classes.file(owner) else {
            continue;
        };
        let declaring = linker.bean_discovery.annotations(owner, &file, |_| true)?;
        let meta = selection::stereotype_info(&declaring, linker)?;
        if !linker
            .bean_discovery
            .accepts(owner, &declaring, meta.bean_defining, linker)?
            || !Qualifiers::included(owner, &declaring, linker)?
        {
            continue;
        }
        let (access, generic) = producer::metadata(owner, &target, linker)?;
        let attrs = linker.bean_discovery.member_annotations(
            owner,
            &file,
            &target.name,
            &target.descriptor,
        )?;
        ensure!(
            target.name != "<init>"
                && access & ABSTRACT == 0
                && !injected(&attrs)
                && !attrs
                    .iter()
                    .any(|a| a.descriptor == "Ljakarta/enterprise/inject/Produces;"),
            "invalid disposer {}.{}",
            target.class,
            target.name
        );
        let annotations = linker.bean_discovery.parameter_annotations(
            owner,
            &file,
            &target.name,
            &target.descriptor,
        )?;
        let mut parameters = target
            .descriptor
            .strip_prefix('(')
            .and_then(|s| s.split_once(')'))
            .context("invalid disposer descriptor")?
            .0;
        let sig = generic.as_deref().and_then(signatures::method);
        let mut disposed = None;
        for (index, annotations) in annotations.iter().enumerate() {
            ensure!(
                !annotations.iter().any(|a| matches!(
                    a.descriptor.as_str(),
                    "Ljakarta/enterprise/event/Observes;"
                        | "Ljakarta/enterprise/event/ObservesAsync;"
                )),
                "observer cannot be a disposer {}.{}",
                target.class,
                target.name
            );
            let ty = InjectionType::read(&mut parameters, linker)?;
            if !annotations.iter().any(|a| a.descriptor == DISPOSES) {
                continue;
            }
            ensure!(
                disposed.is_none(),
                "multiple @Disposes parameters in {}.{}",
                target.class,
                target.name
            );
            let arguments = match sig.as_ref().and_then(|s| s.formals.get(index)) {
                Some(Type::Class { arguments, .. }) => arguments.clone(),
                _ => vec![],
            };
            disposed = Some(Request {
                archive: -1,
                ty: ty.class,
                qualifiers: Qualifiers::read(annotations, linker)?,
                arguments,
            });
        }
        let request = disposed.context("missing @Disposes parameter")?;
        let mut matched = false;
        let producers: Vec<_> = linker
            .bean_discovery
            .producers
            .iter()
            .filter(|p| p.class == target.class)
            .cloned()
            .collect();
        for producer in producers {
            if producer::candidate(&producer, &request, linker)?.is_some() {
                matched = true;
                ensure!(
                    linker
                        .bean_discovery
                        .disposers
                        .insert(producer.clone(), target.clone())
                        .is_none(),
                    "multiple disposers for {}.{}",
                    producer.class,
                    producer.name
                );
            }
        }
        ensure!(
            matched,
            "unmatched disposer {}.{}",
            target.class,
            target.name
        );
    }
    Ok(())
}

// Local 0 is a contextual product holder or the direct Producer.dispose argument.
// Locals 1 and 2 preserve the first exception,
// 3 holds the product and 4 owns dependent objects for this invocation.
pub(in crate::wasm::bytecode) fn dispose<R: Read + Seek>(
    holder: Option<u32>,
    target: &MethodRef,
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = vec![W::LocalGet(0)];
    if let Some(holder) = holder {
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(holder)),
            W::StructGet {
                struct_type_index: holder,
                field_index: 0,
            },
        ]);
    }
    code.extend([W::LocalSet(3), linker.new_object(OBJECT), W::LocalSet(4)]);
    let mut call = Vec::new();
    let owner = linker.classes.load(&target.class)?;
    let (access, generic) = producer::metadata(owner, target, linker)?;
    let invoke = if access & STATIC != 0 {
        call.push(W::Call(linker.initialize(owner)));
        linker.call(owner, target, false)?
    } else {
        let declaring = Bean {
            class: owner,
            arguments: Default::default(),
            producer: None,
            synthetic: None,
            origin: None,
            delegate: None,
        };
        build(declaring.clone(), linker)?;
        let get = linker
            .contextual_instance(&declaring)
            .context("circular disposer declaration")?;
        call.extend([W::LocalGet(4), W::RefNull(NULL_REF), W::Call(get)]);
        if access & PRIVATE != 0 {
            linker.special_call(owner, target, false)?.0
        } else {
            linker.virtual_call(owner, target, false)?.0
        }
    };
    let (args, _, result) = injection_arguments(
        owner,
        target,
        generic.as_deref(),
        ArgumentScope::Injection(&generics::Bindings::default()),
        None,
        &[],
        linker,
    )?;
    call.extend(bind_owner(&args, 4));
    call.push(W::Call(invoke));
    if result {
        call.push(W::Drop)
    }
    let release = linker.dependents()?.release;
    remember_failure(call, &mut code);
    remember_failure([W::LocalGet(4), W::Call(release)], &mut code);
    throw_failure(&mut code);
    code.push(W::End);
    Ok(Body::new([PAYLOAD; 4], code))
}
