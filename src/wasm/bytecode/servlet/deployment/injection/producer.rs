//! Link CDI producer members to the same WasmGC methods and fields used by
//! ordinary bytecode. The declaring bean and its product have separate lifetimes.
use super::*;
use selection::Rank;

fn product_descriptor(target: &MethodRef) -> &str {
    target
        .descriptor
        .strip_prefix('(')
        .and_then(|d| d.split_once(')'))
        .map_or(target.descriptor.as_str(), |(_, ret)| ret)
}

pub(super) fn metadata<R: Read + Seek>(
    owner: u32,
    target: &MethodRef,
    linker: &Linker<R>,
) -> Result<(u16, Option<String>)> {
    let file = linker
        .classes
        .file(owner)
        .context("missing producer owner")?;
    if target.descriptor.starts_with('(') {
        file.methods
            .iter()
            .find(|m| m.name == target.name && m.descriptor == target.descriptor)
            .map(|m| (m.access, m.signature.clone()))
    } else {
        file.fields
            .iter()
            .find(|m| m.name == target.name && m.descriptor == target.descriptor)
            .map(|m| (m.access, m.signature.clone()))
    }
    .context("missing producer member")
}

pub(super) fn candidate<R: Read + Seek>(
    target: &MethodRef,
    request: &Request,
    linker: &mut Linker<R>,
) -> Result<Option<(Rank, u32)>> {
    let field = !target.descriptor.starts_with('(');
    let mut descriptor = product_descriptor(target);
    let Ok(product) = InjectionType::read(&mut descriptor, linker) else {
        return Ok(None);
    };
    let class = product.class;
    // Primitive bean types include the corresponding wrapper and Object,
    // without widening to the wrapper's other supertypes (such as Number).
    if product.unbox.is_some() && !matches!(request.ty, OBJECT) && request.ty != class {
        return Ok(None);
    }
    if !linker.classes.is_assignable(class, request.ty) {
        return Ok(None);
    }
    let owner = linker.classes.load(&target.class)?;
    if linker
        .bean_discovery
        .excluded(linker.classes.archive_unit(owner))
    {
        return Ok(None);
    }
    let file = linker
        .classes
        .file(owner)
        .context("missing producer owner")?;
    let declaring = file.runtime_annotations(|_| true)?;
    let meta = selection::stereotypes(&declaring, linker)?;
    if !linker
        .bean_discovery
        .accepts(owner, &declaring, &meta, linker)?
        || !Qualifiers::included(owner, &declaring, linker)?
    {
        return Ok(None);
    }
    let mut annotations =
        file.runtime_member_annotations(&target.name, &target.descriptor, field)?;
    if !request.qualifiers.accepts(&annotations, class, Some(target), linker)? {
        return Ok(None);
    }
    if !request.arguments.is_empty() {
        let (_, generic) = metadata(owner, target, linker)?;
        let result = generic.as_deref().and_then(|s| {
            if field {
                signatures::field(s)
            } else {
                signatures::method(s).map(|sig| sig.result)
            }
        });
        let args = match result {
            Some(Type::Class { arguments, .. }) => arguments,
            _ => Vec::new(),
        };
        if !generics::matches_arguments(
            &generics::arguments(class, &args, request.ty, linker)?,
            &request.arguments,
            linker,
        )? {
            return Ok(None);
        }
    }
    // Qualifiers belong to the producer itself. Alternative selection can
    // also come from the class that declares it.
    let mut product_meta = selection::stereotypes(&annotations, linker)?;
    for descriptor in [
        "Ljakarta/enterprise/inject/Alternative;",
        "Ljakarta/annotation/Priority;",
    ] {
        if !annotations
            .iter()
            .chain(&product_meta)
            .any(|a| a.descriptor == descriptor)
            && let Some(a) = declaring
                .iter()
                .chain(&meta)
                .find(|a| a.descriptor == descriptor)
        {
            product_meta.push(a.clone());
        }
    }
    annotations.retain(|a| a.descriptor != "Ljakarta/enterprise/inject/Produces;");
    Ok(
        selection::member_rank(class, request.ty, &annotations, &product_meta, linker)?
            .map(|rank| (rank, class)),
    )
}

pub(super) fn scope<R: Read + Seek>(
    target: &MethodRef,
    linker: &mut Linker<R>,
) -> Result<BeanScope> {
    let owner = linker.classes.load(&target.class)?;
    let file = linker
        .classes
        .file(owner)
        .context("missing producer owner")?;
    let annotations = file.runtime_member_annotations(
        &target.name,
        &target.descriptor,
        !target.descriptor.starts_with('('),
    )?;
    ensure!(
        !injected(&annotations),
        "producer cannot also be an injection point"
    );
    let mut scopes = annotations
        .iter()
        .filter_map(|a| BeanScope::from_descriptor(&a.descriptor));
    if let Some(scope) = scopes.next() {
        ensure!(scopes.next().is_none(), "conflicting producer scopes");
        return Ok(scope);
    }
    let mut scope = None;
    for value in selection::stereotypes(&annotations, linker)?
        .iter()
        .filter_map(|a| BeanScope::from_descriptor(&a.descriptor))
    {
        ensure!(
            scope.is_none_or(|s| s == value),
            "conflicting producer stereotype scopes"
        );
        scope = Some(value);
    }
    Ok(scope.unwrap_or(BeanScope::Dependent))
}

pub(super) fn factory<R: Read + Seek>(
    bean: Bean,
    target: &MethodRef,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let owner = linker.classes.load(&target.class)?;
    let field = !target.descriptor.starts_with('(');
    let scope = scope(target, linker)?;
    let proxy = client_proxy(&bean, scope, linker)?;
    // A producer may return the same Java object for several injection
    // contexts. Keep each context's dependencies on its own holder.
    let disposer = linker.bean_discovery.disposers.get(target).cloned();
    let has_arguments = !field && !target.descriptor.starts_with("()");
    let holder = (scope != BeanScope::Dependent || disposer.is_some() || has_arguments)
        .then(|| linker.classes.define_product_holder(owner));
    let (access, generic) = metadata(owner, target, linker)?;
    let is_static = access & STATIC != 0;
    let mut body = Vec::new();
    let mut cleanup = Vec::new();
    if is_static {
        body.push(W::Call(linker.initialize(owner)));
    } else {
        let declaring = Bean {
            class: owner,
            arguments: Default::default(),
            producer: None,
            delegate: None,
        };
        build(declaring.clone(), linker)?;
        let get = linker
            .contextual_instance(&declaring)
            .context("circular producer declaration")?;
        if bean_scope(owner, linker)? == BeanScope::Dependent {
            body.extend([linker.new_object(OBJECT), W::LocalTee(2)]);
            cleanup.push(2);
        } else {
            body.push(W::RefNull(NULL_REF));
        }
        body.extend([W::RefNull(NULL_REF), W::Call(get)]);
    }
    if field {
        let slot = linker.constant_field(owner, target, is_static)?;
        if is_static {
            body.push(W::GlobalGet(slot.index));
        } else {
            body.extend([
                W::RefCastNonNull(HeapType::Concrete(slot.owner)),
                W::StructGet {
                    struct_type_index: slot.owner,
                    field_index: slot.index,
                },
            ]);
        }
    } else {
        let (args, temporary, _) = injection_arguments(
            target,
            generic.as_deref(),
            &generics::Bindings::default(),
            None,
            linker,
        )?;
        if temporary {
            body.extend([linker.new_object(OBJECT), W::LocalSet(4)]);
            cleanup.push(4);
        }
        body.extend(bind_owner(&args, if holder.is_some() { 6 } else { 0 }));
        let call = if is_static {
            linker.call(owner, target, false)?
        } else if access & PRIVATE != 0 {
            linker.special_call(owner, target, false)?.0
        } else {
            linker.virtual_call(owner, target, false)?.0
        };
        body.push(W::Call(call));
    }
    let descriptor = product_descriptor(target);
    if let Some(primitive) = Primitive::of(descriptor.as_bytes()[0]) {
        body.extend(crate::wasm::bytecode::link::narrow(descriptor));
        body.push(W::Call(linker.wrapper_factory(primitive)));
    }
    // An earlier failure may have prevented a later temporary owner
    // from being allocated. Always finish cleanup and preserve the first error.
    let mut finish = Vec::new();
    if !cleanup.is_empty() {
        let release = linker.dependents()?.release;
        for local in cleanup {
            finish.extend([
                W::LocalGet(local),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            remember_failure_at([W::LocalGet(local), W::Call(release)], 5, 8, &mut finish);
            finish.push(W::End);
        }
    }
    let mut code = Vec::new();
    let locals = if holder.is_some() || !finish.is_empty() {
        vec![
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I64,
            PAYLOAD,
        ]
    } else {
        vec![]
    };
    if let Some(holder) = holder {
        let storage = Storage::new(scope, holder, 6, 7, linker)?;
        let cast = || W::RefCastNonNull(HeapType::Concrete(holder));
        storage.lookup(
            &mut code,
            &[
                cast(),
                W::StructGet {
                    struct_type_index: holder,
                    field_index: 0,
                },
            ],
        );
        code.extend([W::StructNewDefault(holder), W::LocalSet(6)]);
        if scope == BeanScope::Dependent {
            body.push(W::LocalSet(3));
        } else {
            body.push(W::LocalTee(3));
            if scope.passivating_dependency().is_some() {
                let serializable = linker.classes.load_builtin(Builtin::Serializable);
                linker.type_test(serializable, &mut body);
                body.push(W::I32Eqz);
            } else {
                body.push(W::RefIsNull);
            }
            body.push(W::If(BlockType::Empty));
            body.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalProductException),
            ));
            body.push(W::End);
        }
        let release = linker.dependents()?.release;
        run_and_catch(body, [W::LocalSet(5)], &mut code);
        code.extend(finish);
        code.extend([
            W::LocalGet(5),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        preserve_failure([W::LocalGet(6), W::Call(release)], &mut code);
        code.extend([
            W::LocalGet(5),
            W::Throw(TAG),
            W::End,
            W::LocalGet(6),
            cast(),
            W::LocalGet(3),
            W::StructSet {
                struct_type_index: holder,
                field_index: 0,
            },
        ]);
        let callbacks = disposer
            .into_iter()
            .map(|method| linker.disposer(holder, method))
            .collect();
        if scope == BeanScope::Dependent {
            // The dependent list takes the instance from local 2 and uses
            // local 3 as scratch. Preserve the original result in the holder.
            code.extend([W::LocalGet(6), W::LocalSet(2)]);
            linker.dependents()?.register(holder, callbacks, &mut code);
            code.extend([
                W::LocalGet(6),
                cast(),
                W::StructGet {
                    struct_type_index: holder,
                    field_index: 0,
                },
            ]);
        } else {
            storage.publish(
                callbacks,
                proxy.map(|(_, _, global)| global),
                linker,
                &mut code,
            )?;
            code.push(W::LocalGet(3));
        }
    } else if finish.is_empty() {
        code = body;
    } else {
        body.push(W::LocalSet(3));
        run_and_catch(body, [W::LocalSet(5)], &mut code);
        code.extend(finish);
        code.extend([
            W::LocalGet(5),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(5),
            W::Throw(TAG),
            W::End,
            W::LocalGet(3),
        ]);
    }
    code.push(W::End);
    let actual = linker.register_bean_factory(bean, Body::new(locals, code));
    if let Some((class, get_proxy, _)) = proxy {
        linker.client_factories.insert(class, (actual, true));
        Ok(get_proxy)
    } else {
        Ok(actual)
    }
}
