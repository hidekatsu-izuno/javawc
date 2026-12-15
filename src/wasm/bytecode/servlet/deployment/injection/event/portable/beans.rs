//! Each discovery phase shares one event across observers of a declaration.
use super::*;
use crate::wasm::bytecode::cdi::spi::call;

pub(super) struct Filter {
    pub(super) kind: S,
    arguments: Vec<Argument>,
}

impl Filter {
    pub(super) fn parse(name: &str, signature: Option<&str>, index: usize) -> Option<Self> {
        let kind = [
            S::ProcessProducer,
            S::ProcessInjectionTarget,
            S::ProcessInjectionPoint,
            S::ProcessBeanAttributes,
            S::ProcessBean,
            S::ProcessManagedBean,
            S::ProcessProducerField,
            S::ProcessProducerMethod,
        ]
        .into_iter()
        .find(|s| s.name() == name)?;
        let arguments = signature
            .and_then(signatures::method)
            .and_then(|s| match s.formals.get(index) {
                Some(Type::Class { arguments, .. }) => Some(arguments.clone()),
                _ => None,
            })
            .unwrap_or_default();
        Some(Self { kind, arguments })
    }
    pub(super) fn accepts<R: Read + Seek>(
        &self,
        kind: S,
        owner: u32,
        product: u32,
        l: &mut Linker<R>,
    ) -> Result<bool> {
        let types = match self.kind {
            S::ProcessProducerField | S::ProcessProducerMethod if self.kind == kind => {
                &[product, owner][..]
            }
            S::ProcessProducer if kind != S::ProcessManagedBean => &[owner, product][..],
            S::ProcessBeanAttributes => &[product][..],
            S::ProcessBean | S::ProcessInjectionPoint => &[owner][..],
            S::ProcessManagedBean | S::ProcessInjectionTarget if kind == S::ProcessManagedBean => {
                &[owner][..]
            }
            _ => return Ok(false),
        };
        for (bound, &actual) in self.arguments.iter().zip(types) {
            let matched = match bound {
                Argument::Any => true,
                Argument::Exact(Type::Class { name, .. }) => l.classes.name(actual) == name,
                Argument::Extends(Type::Class { name, .. }) => {
                    let upper = l.classes.load(name)?;
                    l.classes.is_assignable(actual, upper)
                }
                Argument::Super(Type::Class { name, .. }) => {
                    let lower = l.classes.load(name)?;
                    l.classes.is_assignable(lower, actual)
                }
                _ => false,
            };
            if !matched {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

pub(super) fn emit<R: Read + Seek>(
    callbacks: &[Callback],
    l: &mut Linker<R>,
    code: &mut Code,
    validation: &mut Code,
) -> Result<()> {
    let request = Request {
        archive: 0,
        ty: OBJECT,
        qualifiers: Qualifiers::any(),
        arguments: vec![],
    };
    let mut candidates = selection::eligible(&request, l)?;
    // Notify class observers before producer observers.
    candidates.sort_by_key(|(_, _, member)| member.is_some());
    let event = l.global(Value::Ref(OBJECT));
    let view = l.global(Value::Ref(OBJECT));
    let bean = l.global(Value::Ref(OBJECT));
    let declaration = l.global(Value::Ref(OBJECT));
    let mut registrations = vec![];
    let mut discovery = vec![];
    let mut producers = false;
    for (_, product, member) in candidates {
        // Finish class discovery before processing producer injection points.
        if member.is_some() && !producers {
            code.append(&mut discovery);
            producers = true;
        }
        let (kind, owner) = match &member {
            Some(m) => (
                if m.descriptor.starts_with('(') {
                    S::ProcessProducerMethod
                } else {
                    S::ProcessProducerField
                },
                l.classes.load(&m.class)?,
            ),
            None => (S::ProcessManagedBean, product),
        };
        let mut points = vec![];
        let mut attributes = vec![];
        let mut factories = vec![];
        let mut selected = vec![];
        for callback in callbacks {
            let filter = callback.bean.as_ref().expect("bean observer");
            if filter.accepts(kind, owner, product, l)? {
                match filter.kind {
                    S::ProcessInjectionPoint => points.push(callback),
                    S::ProcessBeanAttributes => attributes.push(callback),
                    S::ProcessInjectionTarget | S::ProcessProducer => factories.push(callback),
                    _ => selected.push(callback),
                }
            }
        }
        let inspect = !attributes.is_empty() || !factories.is_empty();
        // Resolve through the manager's cached view to preserve Bean identity.
        if points.is_empty() && !inspect && selected.is_empty() {
            continue;
        }
        let mut lookup = manager_reference(selection::archive(owner, l), l);
        lookup.extend([
            W::Call(bean_id(product, member.as_ref(), None, l)),
            call(S::BeanManager, "getPassivationCapableBean", l)?,
            W::GlobalSet(bean),
        ]);
        if !points.is_empty() {
            code.extend_from_slice(&lookup);
            injection_points(&points, bean, event, l, code)?;
            validation.extend_from_slice(&lookup);
            validate_points(owner, bean, l, validation)?;
        }
        if !inspect && selected.is_empty() {
            continue;
        }
        let mut site = vec![
            W::Call(l.class_mirror(owner).1),
            W::Call(l.cdi_annotated_types()),
            W::GlobalSet(view),
            NIL,
            W::I32Const(0),
            W::GlobalGet(view),
        ];
        if let Some(m) = &member {
            AnnotatedTypes::member(owner, m, l, &mut site)?;
        }
        let code = &mut discovery;
        if inspect {
            code.extend_from_slice(&lookup);
        }
        if !factories.is_empty() {
            code.extend_from_slice(&site);
            code.extend([W::GlobalSet(declaration), W::GlobalGet(declaration)]);
            factory(member.as_ref(), owner, bean, declaration, l, code)?;
            // Retain the original for comparison after the final observer.
            // All views, including those queried during ProcessInjectionPoint,
            // see changes made by setProducer and setInjectionTarget immediately.
            let descriptor = l.builtin_instance(Builtin::Cdi(cdi::Class::BeanDescriptor));
            let binding = l.builtin_instance(Builtin::Cdi(cdi::Class::FactoryBinding));
            let cell = || {
                [
                    W::GlobalGet(bean),
                    cast(descriptor),
                    W::StructGet {
                        struct_type_index: descriptor,
                        field_index: cdi::configuration::BEAN_BINDING,
                    },
                ]
            };
            code.push(W::GlobalSet(declaration));
            code.extend(cell());
            code.extend([
                cast(binding),
                W::GlobalGet(declaration),
                W::StructSet {
                    struct_type_index: binding,
                    field_index: 0,
                },
            ]);
            code.extend(cell());
            let (phase, slot) = if let Some(member) = &member {
                code.extend([NIL, W::I32Const(0)]);
                (S::ProcessProducer, producer::override_slot(member, l))
            } else {
                (S::ProcessInjectionTarget, targets::slot(owner, l))
            };
            let ty = l.builtin_instance(Builtin::Cdi(cdi::Class::PhaseEvent(phase)));
            notify(ty, event, &factories, l, code);
            // Keep the direct factory when observers only inspected the event.
            code.extend(cell());
            code.extend(cdi::configuration::read(binding));
            code.extend([
                W::GlobalSet(slot),
                W::GlobalGet(slot),
                W::GlobalGet(declaration),
                W::RefEq,
                W::If(E),
                NIL,
                W::GlobalSet(slot),
            ]);
            code.extend(cell());
            code.extend([
                cast(binding),
                NIL,
                W::StructSet {
                    struct_type_index: binding,
                    field_index: 0,
                },
                W::End,
            ]);
        }
        if !attributes.is_empty() {
            let ty = l.builtin_instance(Builtin::Cdi(cdi::Class::PhaseEvent(
                S::ProcessBeanAttributes,
            )));
            code.extend_from_slice(&site);
            for getter in [
                "getTypes",
                "getQualifiers",
                "getScope",
                "getName",
                "getStereotypes",
                "isAlternative",
            ] {
                code.extend([W::GlobalGet(bean), call(S::BeanAttributes, getter, l)?]);
            }
            code.push(W::StructNew(
                l.builtin_instance(Builtin::Cdi(cdi::Class::Attributes)),
            ));
            notify(ty, event, &attributes, l, code);
        }
        if selected.is_empty() {
            continue;
        }
        // All declarations finish discovery before the first ProcessBean.
        let code = &mut registrations;
        let ty = l.builtin_instance(Builtin::Cdi(cdi::Class::PhaseEvent(kind)));
        code.extend(lookup);
        code.extend(site);
        code.push(W::GlobalGet(bean));
        if let Some(dispose) = member
            .as_ref()
            .and_then(|m| l.bean_discovery.disposers.get(m))
            .cloned()
        {
            let file = l.classes.file(owner).context("disposer owner")?;
            let parameters = l.bean_discovery.parameter_annotations(
                owner,
                &file,
                &dispose.name,
                &dispose.descriptor,
            )?;
            let position = parameters
                .iter()
                .position(|p| p.iter().any(|a| a.descriptor == disposer::DISPOSES))
                .context("missing disposed parameter")?;
            code.push(W::GlobalGet(view));
            AnnotatedTypes::member(owner, &dispose, l, code)?;
            code.extend([
                call(S::AnnotatedCallable, "getParameters", l)?,
                W::I32Const(position as i32),
                W::Call(virtual_call(
                    Builtin::by_name("java/util/List").unwrap(),
                    "get",
                    "(I)Ljava/lang/Object;",
                    l,
                )?),
            ]);
        } else {
            code.push(NIL);
        }
        notify(ty, event, &selected, l, code);
    }
    code.extend(discovery);
    code.extend(registrations);
    code.extend([
        NIL,
        W::GlobalSet(declaration),
        NIL,
        W::GlobalSet(bean),
        NIL,
        W::GlobalSet(view),
        NIL,
        W::GlobalSet(event),
    ]);
    Ok(())
}

// Bind the target to the managed bean, or the producer to its product bean.
// Instance producer methods and fields also need the declaring bean as receiver.
fn factory<R: Read + Seek>(
    member: Option<&MethodRef>,
    owner: u32,
    bean: u32,
    declaration: u32,
    l: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    let manager = manager_reference(selection::archive(owner, l), l);
    code.extend_from_slice(&manager);
    code.push(W::GlobalGet(declaration));
    if let Some(member) = member {
        // A linked producer knows its disposer, unlike a standalone
        // BeanManager.getProducerFactory created from an annotated member.
        let selector = if let Some(method) = l.bean_discovery.disposers.get(member).cloned() {
            let callback = l.direct_disposer(method);
            l.bean_discovery.portable_disposers.insert_full(callback).0 as i32 + 1
        } else {
            0
        };
        code.push(W::GlobalGet(bean));
        code.extend(manager);
        code.extend([
            W::Call(bean_id(owner, None, None, l)),
            call(S::BeanManager, "getPassivationCapableBean", l)?,
            W::I32Const(i32::from(!member.descriptor.starts_with('('))),
            W::I32Const(selector),
            W::StructNew(l.builtin_instance(Builtin::Cdi(cdi::Class::MemberProducer))),
        ]);
    } else {
        code.extend([
            call(S::BeanManager, "getInjectionTargetFactory", l)?,
            W::GlobalGet(bean),
            call(S::InjectionTargetFactory, "createInjectionTarget", l)?,
        ]);
    }
    Ok(())
}

fn notify<R: Read + Seek>(
    ty: u32,
    event: u32,
    callbacks: &[&Callback],
    l: &mut Linker<R>,
    code: &mut Code,
) {
    code.extend([W::StructNew(ty), W::GlobalSet(event)]);
    for callback in callbacks {
        callback.emit(event, code);
        if callback
            .bean
            .as_ref()
            .is_some_and(|filter| filter.kind == S::ProcessProducer)
        {
            cdi::configuration::complete(ty, event, l, code);
        }
    }
    seal(ty, event, code);
    check_problem(ty, event, S::DefinitionException, l, code);
}

// Leave the next point on the stack in an open block/loop pair.
fn iterate_points<R: Read + Seek>(
    bean: u32,
    cursor: u32,
    l: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    let iterator = Builtin::by_name("java/util/Iterator").unwrap();
    code.extend([
        W::GlobalGet(bean),
        call(S::Bean, "getInjectionPoints", l)?,
        W::Call(virtual_call(
            Builtin::by_name("java/util/Set").unwrap(),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::GlobalSet(cursor),
        W::Block(E),
        W::Loop(E),
        W::GlobalGet(cursor),
        W::Call(virtual_call(iterator, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::GlobalGet(cursor),
        W::Call(virtual_call(iterator, "next", "()Ljava/lang/Object;", l)?),
    ]);
    Ok(())
}

fn validate_points<R: Read + Seek>(
    owner: u32,
    bean: u32,
    l: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    let cursor = l.global(Value::Ref(OBJECT));
    let point = l.global(Value::Ref(OBJECT));
    iterate_points(bean, cursor, l, code)?;
    code.push(W::GlobalSet(point));
    code.extend(manager_reference(selection::archive(owner, l), l));
    code.extend([
        W::GlobalGet(point),
        call(S::BeanManager, "validate", l)?,
        W::Br(0),
        W::End,
        W::End,
        NIL,
        W::GlobalSet(point),
        NIL,
        W::GlobalSet(cursor),
        NIL,
        W::GlobalSet(bean),
    ]);
    Ok(())
}

fn injection_points<R: Read + Seek>(
    callbacks: &[&Callback],
    bean: u32,
    event: u32,
    l: &mut Linker<R>,
    code: &mut Code,
) -> Result<()> {
    let cursor = l.global(Value::Ref(OBJECT));
    let point = l.global(Value::Ref(OBJECT));
    let ty = l.builtin_instance(Builtin::Cdi(cdi::Class::PhaseEvent(
        S::ProcessInjectionPoint,
    )));
    iterate_points(bean, cursor, l, code)?;
    code.extend([
        W::GlobalSet(point),
        NIL,
        W::I32Const(0),
        W::GlobalGet(point),
        NIL,
        W::I32Const(0),
        W::StructNew(ty),
        W::GlobalSet(event),
    ]);
    for callback in callbacks {
        let bound = callback.bean.as_ref().unwrap().arguments.get(1);
        let Some(bound) = bound.filter(|arg| !matches!(arg, Argument::Any)) else {
            callback.emit(event, code);
            cdi::configuration::point::complete(ty, event, l, code)?;
            continue;
        };
        let (Argument::Exact(Type::Class { name, .. })
        | Argument::Extends(Type::Class { name, .. })
        | Argument::Super(Type::Class { name, .. })) = bound
        else {
            continue;
        };
        let class = l.classes.load(name)?;
        let mirror = W::Call(l.class_mirror(class).1);
        let actual = [W::GlobalGet(point), call(S::InjectionPoint, "getType", l)?];
        if matches!(bound, Argument::Exact(_)) {
            code.extend(actual);
            code.extend([mirror, W::RefEq]);
        } else {
            code.extend_from_slice(&actual);
            let class = l.classes.load("java/lang/Class")?;
            l.type_test(class, code);
            code.push(W::If(E));
            if matches!(bound, Argument::Extends(_)) {
                code.push(mirror);
                code.extend(actual);
            } else {
                code.extend(actual);
                code.push(mirror);
            }
            code.push(W::Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                l,
            )?));
        }
        code.push(W::If(E));
        callback.emit(event, code);
        cdi::configuration::point::complete(ty, event, l, code)?;
        code.push(W::End);
        if !matches!(bound, Argument::Exact(_)) {
            code.push(W::End);
        }
    }
    seal(ty, event, code);
    check_problem(ty, event, S::DefinitionException, l, code);
    let point_ty = l.builtin_instance(Builtin::Cdi(cdi::Class::Point));
    let binding = l.builtin_instance(Builtin::Cdi(cdi::Class::FactoryBinding));
    let descriptor = l.builtin_instance(Builtin::Cdi(cdi::Class::BeanDescriptor));
    let replacement = || {
        [
            W::GlobalGet(event),
            cast(ty),
            W::StructGet {
                struct_type_index: ty,
                field_index: 2,
            },
        ]
    };
    code.extend(replacement());
    code.extend([
        W::GlobalGet(point),
        W::RefEq,
        W::I32Eqz,
        W::If(E),
        W::GlobalGet(point),
        cast(point_ty),
        W::StructGet {
            struct_type_index: point_ty,
            field_index: 7,
        },
        cast(binding),
    ]);
    code.extend(replacement());
    // Invalidate the original set without changing the iterator in flight.
    code.extend([
        W::StructSet {
            struct_type_index: binding,
            field_index: 0,
        },
        W::GlobalGet(bean),
        cast(descriptor),
        NIL,
        W::StructSet {
            struct_type_index: descriptor,
            field_index: 10,
        },
        W::End,
        W::Br(0),
        W::End,
        W::End,
        NIL,
        W::GlobalSet(cursor),
        NIL,
        W::GlobalSet(point),
    ]);
    Ok(())
}
