//! Bind startup registrations to the concrete web component classes in the WAR.
use super::*;
use crate::java::classfile::{ABSTRACT, PUBLIC};

pub(super) struct Factory {
    availability: Option<availability::Plan>,
    candidates: Vec<Candidate>,
    equals: u32,
    invalid: u32,
}

struct Candidate {
    name: u32,
    class: u32,
    constructor: Option<(u32, u32)>,
    lifecycle: lifecycle::Callbacks,
}

// Called only when addFilter or addServlet is reachable. Do not retain constructors for
// unrelated application classes or use the general reflection dispatcher.
pub(in crate::wasm::bytecode::servlet) fn prepare_components<R: Read + Seek>(
    filter: bool,
    linker: &mut Linker<R>,
) -> Result<bool> {
    let Some(plan) = linker.servlet_deployment() else {
        return Ok(false);
    };
    let Some(filters) = &plan.filters else {
        return Ok(false);
    };
    let components = if filter {
        &filters.components
    } else {
        &plan.servlets
    };
    if components.dynamic.is_some() {
        return Ok(true);
    }
    let callbacks = plan.listener_callbacks.clone();
    let interface = linker.classes.load_builtin(Builtin::Servlet(if filter {
        Class::Filter
    } else {
        Class::Servlet
    }));
    let mut candidates = Vec::new();
    for name in linker.classes.classpath_class_names() {
        let Ok(class) = linker.classes.load(&name) else {
            continue;
        };
        if linker.classes.access(class) & ABSTRACT != 0
            || !linker.classes.is_assignable(class, interface)
        {
            continue;
        }
        let Some(file) = linker.classes.file(class) else {
            continue;
        };
        let constructor = if file.access & PUBLIC != 0
            && file
                .methods
                .iter()
                .any(|m| m.name == CONSTRUCTOR && m.descriptor == "()V" && m.access & PUBLIC != 0)
        {
            linker.allocate(OBJECT, &name)?;
            let target = MethodRef {
                class: name.clone(),
                name: CONSTRUCTOR.into(),
                descriptor: "()V".into(),
            };
            linker
                .construct(OBJECT, &target, class, class)?
                .map(|init| (linker.initialize(class), init))
        } else {
            None
        };
        let lifecycle = if let Some(callbacks) = &callbacks {
            lifecycle::Callbacks::link(class, &[], Some(callbacks), linker)?
        } else {
            Default::default()
        };
        candidates.push(Candidate {
            name: text(&name.replace('/', "."), linker),
            class,
            constructor,
            lifecycle,
        });
    }
    let factory = Factory {
        availability: if filter {
            None
        } else {
            let reg = linker
                .classes
                .load_builtin(Builtin::Servlet(Class::ServletRegistrationImpl));
            Some(availability::Plan::dynamic(reg, linker)?)
        },
        candidates,
        equals: linker.string_equals(),
        invalid: linker.exception(Builtin::IllegalArgumentException),
    };
    let plan = linker.servlet_deployment().unwrap();
    let components = if filter {
        &mut plan.filters.as_mut().unwrap().components
    } else {
        &mut plan.servlets
    };
    components.dynamic = Some(factory);
    Ok(true)
}

// Shared scratch locals in the deployment start and stop functions.
const INSTANCE: u32 = 0;
const ENTRY: u32 = 4;
const INDEX: u32 = 5;

impl Components {
    fn active_field(&self) -> u32 {
        if self.filter {
            registration::ACTIVE
        } else {
            registration::SERVLET_ACTIVE
        }
    }
    fn supplied_field(&self) -> u32 {
        if self.filter {
            registration::SUPPLIED
        } else {
            registration::SERVLET_SUPPLIED
        }
    }
    pub(super) fn registration_at(&self, context: &Context, slot: u32, code: &mut Vec<W<'static>>) {
        self.catalog(context, code);
        code.extend([
            W::LocalGet(slot),
            W::I32Const(2),
            W::I32Mul,
            W::I32Const(1),
            W::I32Add,
            W::ArrayGet(self.pairs),
            emit::cast(self.registration),
        ]);
    }

    pub(super) fn catalog(&self, context: &Context, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(context.global),
            emit::cast(context.class),
            W::StructGet {
                struct_type_index: context.class,
                field_index: if self.filter {
                    registration::FILTERS
                } else {
                    registration::SERVLETS
                },
            },
            emit::cast(self.pairs),
        ]);
    }

    fn each_dynamic(
        &self,
        context: &Context,
        reverse: bool,
        code: &mut Vec<W<'static>>,
        body: impl FnOnce(&Factory, &mut Vec<W<'static>>),
    ) {
        let Some(factory) = &self.dynamic else { return };
        let first = (2 * self.entries.len()) as i32;
        if reverse {
            self.catalog(context, code);
            code.push(W::ArrayLen);
        } else {
            code.push(W::I32Const(first));
        }
        code.extend([
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
        ]);
        if reverse {
            code.extend([
                W::I32Const(first),
                W::I32LeU,
                W::BrIf(1),
                W::LocalGet(INDEX),
                W::I32Const(2),
                W::I32Sub,
                W::LocalSet(INDEX),
            ]);
        } else {
            self.catalog(context, code);
            code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
        }
        self.catalog(context, code);
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::ArrayGet(self.pairs),
            W::LocalSet(ENTRY),
        ]);
        body(factory, code);
        if !reverse {
            code.extend([
                W::LocalGet(INDEX),
                W::I32Const(2),
                W::I32Add,
                W::LocalSet(INDEX),
            ]);
        }
        code.extend([W::Br(0), W::End, W::End]);
    }

    pub(super) fn start_dynamic(&self, context: &Context, code: &mut Vec<W<'static>>) {
        self.each_dynamic(context, false, code, |factory, code| {
            self.initialize_dynamic(factory, context, ENTRY, INSTANCE, code);
        });
    }
    pub(super) fn activate_eager_slot(
        &self,
        context: &Context,
        slot: u32,
        code: &mut Vec<W<'static>>,
    ) {
        const REG: u32 = 9;
        const SECONDS: u32 = 8;
        let factory = self.dynamic.as_ref().expect("dynamic servlet factory");
        let availability = factory.availability.as_ref().expect("servlet availability");
        self.registration_at(context, slot, code);
        code.extend([W::LocalSet(REG), W::Block(BlockType::Empty)]);
        exceptions::open_catch(code);
        self.initialize_dynamic(factory, context, REG, INSTANCE, code);
        code.push(W::Br(2));
        exceptions::close_catch(code);
        availability.record(REG, INSTANCE, SECONDS, code);
        code.push(W::End);
    }

    pub(super) fn dispatch_dynamic(
        &self,
        context: &Context,
        filters: &Filters,
        code: &mut Vec<W<'static>>,
    ) {
        use availability::DISPATCH_ENTRY as REG;
        const RECEIVER: u32 = 4;
        const SECONDS: u32 = 5;
        let factory = self.dynamic.as_ref().expect("dynamic servlet factory");
        let availability = factory.availability.as_ref().expect("servlet availability");
        self.registration_at(context, 0, code);
        code.push(W::LocalSet(REG));
        availability.check(code);
        exceptions::open_catch(code);
        self.initialize_dynamic(factory, context, REG, RECEIVER, code);
        code.extend([W::LocalGet(1), W::I32Const(0)]);
        code.extend(emit::get(
            self.registration,
            registration::SERVLET_ACTIVE,
            REG,
        ));
        code.extend([
            W::StructNew(filters.chain),
            W::LocalGet(2),
            W::LocalGet(3),
            W::Call(filters.continue_chain),
            W::Return,
        ]);
        exceptions::close_catch(code);
        availability.record(REG, RECEIVER, SECONDS, code);
        availability.respond(code);
        availability.is_permanent(code);
        code.push(W::If(BlockType::Empty));
        self.unload_dynamic(factory, REG, RECEIVER, false, code);
        code.extend([W::End, W::Return]);
    }

    fn initialize_dynamic(
        &self,
        factory: &Factory,
        context: &Context,
        entry: u32,
        instance: u32,
        code: &mut Vec<W<'static>>,
    ) {
        let reg = self.registration;
        code.extend(emit::get(reg, self.active_field(), entry));
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        code.extend(emit::get(reg, self.supplied_field(), entry));
        code.extend([W::LocalSet(instance), W::Block(BlockType::Empty)]);
        // Tomcat runs instance-manager initialization on supplied filters.
        // A supplied servlet goes straight to Servlet.init instead.
        if !self.filter {
            code.extend([W::LocalGet(instance), W::RefIsNull, W::I32Eqz, W::BrIf(0)]);
        }
        for candidate in &factory.candidates {
            code.extend(emit::get(reg, 2, entry));
            code.extend([
                W::Call(candidate.name),
                W::Call(factory.equals),
                W::If(BlockType::Empty),
            ]);
            if let Some((initialize, constructor)) = candidate.constructor {
                code.extend([
                    W::LocalGet(instance),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Call(initialize),
                    W::StructNewDefault(candidate.class),
                    W::LocalTee(instance),
                    W::Call(constructor),
                    W::End,
                ]);
            }
            code.extend([W::LocalGet(instance), W::RefIsNull, W::BrIf(1)]);
            code.extend(candidate.lifecycle.post_construct(instance));
            code.extend([W::Br(1), W::End]);
        }
        code.extend([
            W::End,
            W::LocalGet(instance),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(factory.invalid));
        code.extend([W::End, W::LocalGet(instance)]);
        code.extend(emit::get(reg, 0, entry));
        code.extend(emit::get(reg, 1, entry));
        code.extend([
            W::GlobalGet(context.global),
            W::StructNew(self.config),
            W::Call(self.init),
            W::LocalGet(entry),
            emit::cast(reg),
            W::LocalGet(instance),
            emit::set(reg, self.active_field()),
            W::End,
        ]);
    }

    pub(super) fn stop_dynamic(&self, context: &Context, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(context.global),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        self.each_dynamic(context, true, code, |factory, code| {
            self.unload_dynamic(factory, ENTRY, INSTANCE, true, code);
        });
        code.push(W::End);
    }

    // Clear the active reference before invoking user code. A permanent
    // failure during service must not trigger destruction again at shutdown.
    fn unload_dynamic(
        &self,
        factory: &Factory,
        entry: u32,
        instance: u32,
        collect: bool,
        code: &mut Vec<W<'static>>,
    ) {
        let reg = self.registration;
        code.extend(emit::get(reg, self.active_field(), entry));
        code.extend([
            W::LocalTee(instance),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(entry),
            emit::cast(reg),
            W::RefNull(NULL_REF),
            emit::set(reg, self.active_field()),
        ]);
        let destroy = [W::LocalGet(instance), W::Call(self.destroy)];
        if collect {
            remember_failure(destroy, code);
        } else {
            code.extend(destroy);
        }
        for candidate in factory
            .candidates
            .iter()
            .filter(|c| c.lifecycle.has_pre_destroy())
        {
            code.extend(emit::get(reg, 2, entry));
            code.extend([
                W::Call(candidate.name),
                W::Call(factory.equals),
                W::If(BlockType::Empty),
            ]);
            let pre = candidate.lifecycle.pre_destroy(instance);
            if collect {
                remember_failure(pre, code);
            } else {
                code.extend(pre);
            }
            code.push(W::End);
        }
        code.push(W::End);
    }
}
