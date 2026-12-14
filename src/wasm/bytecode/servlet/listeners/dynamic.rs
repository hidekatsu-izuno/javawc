//! WasmGC roots for listener instances registered during deployment startup.
use super::super::{context_settings, emit::cast};
use super::*;
use crate::java::classfile::{ABSTRACT, PUBLIC};
use wasm_encoder::ValType;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::servlet) enum Source {
    Instance,
    Class,
    Name,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::servlet) struct DynamicListeners {
    array: u32,
    pub(super) started: u32,
    lifecycle: [u32; 3],
    attributes: [u32; 3],
    session_id: u32,
    managed: u32,
}

impl DynamicListeners {
    pub(super) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            array: linker.classes.load("[Ljava/lang/Object;")?,
            started: linker.global(Value::Int),
            lifecycle: Scope::ALL.map(|_| linker.global(Value::Ref(OBJECT))),
            attributes: Scope::ALL.map(|_| linker.global(Value::Ref(OBJECT))),
            session_id: linker.global(Value::Ref(OBJECT)),
            managed: linker.global(Value::Ref(OBJECT)),
        })
    }

    fn groups(self) -> impl Iterator<Item = (Class, u32)> {
        Scope::ALL
            .into_iter()
            .flat_map(move |scope| {
                [
                    (scope.lifecycle_listener(), self.lifecycle[scope as usize]),
                    (scope.attribute_listener(), self.attributes[scope as usize]),
                ]
            })
            .chain([(Class::SessionIdListener, self.session_id)])
    }

    pub(super) fn clear(self, code: &mut Vec<W<'static>>) {
        for (_, global) in self.groups() {
            code.extend([W::RefNull(NULL_REF), W::GlobalSet(global)]);
        }
    }

    // One entry per constructed instance, even if it receives several
    // categories of events. Release in reverse order after contextDestroyed.
    pub(super) fn release(self, candidates: &[GuestInstance], code: &mut Vec<W<'static>>) {
        self.notify(self.managed, 5, true, code, |row, code| {
            code.extend(row);
            code.extend([
                cast(self.array),
                W::LocalTee(4),
                cast(self.array),
                W::I32Const(0),
                W::ArrayGet(self.array),
                W::LocalSet(0),
            ]);
            for instance in candidates {
                let mut cleanup = Vec::new();
                instance.before_release(0, &mut cleanup);
                if cleanup.is_empty() {
                    continue;
                }
                code.extend([
                    W::LocalGet(4),
                    cast(self.array),
                    W::I32Const(1),
                    W::ArrayGet(self.array),
                    W::RefCastNonNull(wasm_encoder::HeapType::I31),
                    W::I31GetU,
                    W::I32Const(instance.class as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(cleanup);
                code.push(W::End);
            }
        });
        code.extend([W::RefNull(NULL_REF), W::GlobalSet(self.managed)]);
    }

    fn append(self, global: u32, value: u32, code: &mut Vec<W<'static>>) {
        const NEXT: u32 = 3;
        const LEN: u32 = 4;
        let array = self.array;
        code.extend([
            W::GlobalGet(global),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(value),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 1,
            },
            W::GlobalSet(global),
            W::Else,
            W::GlobalGet(global),
            cast(array),
            W::ArrayLen,
            W::LocalTee(LEN),
            W::I32Const(1),
            W::I32Add,
            W::ArrayNewDefault(array),
            W::LocalTee(NEXT),
            cast(array),
            W::I32Const(0),
            W::GlobalGet(global),
            cast(array),
            W::I32Const(0),
            W::LocalGet(LEN),
            W::ArrayCopy {
                array_type_index_dst: array,
                array_type_index_src: array,
            },
            W::LocalGet(NEXT),
            cast(array),
            W::LocalGet(LEN),
            W::LocalGet(value),
            W::ArraySet(array),
            W::LocalGet(NEXT),
            W::GlobalSet(global),
            W::End,
        ]);
    }

    pub(super) fn lifecycle(
        self,
        scope: Scope,
        event: u32,
        index: u32,
        function: u32,
        destroy: bool,
        code: &mut Vec<W<'static>>,
    ) {
        let collect = scope == Scope::Session && destroy;
        self.notify(
            self.lifecycle[scope as usize],
            index,
            destroy,
            code,
            |mut call, code| {
                call.extend([W::LocalGet(event), W::Call(function)]);
                if collect {
                    remember_failure(call, code);
                } else {
                    code.extend(call);
                }
            },
        );
    }
    pub(super) fn context_lifecycle(
        self,
        destroy: bool,
        emit: impl FnOnce(Vec<W<'static>>, &mut Vec<W<'static>>),
        code: &mut Vec<W<'static>>,
    ) {
        self.notify(self.lifecycle[Scope::Context as usize], 5, destroy, code, emit);
    }

    pub(super) fn attribute(
        self,
        scope: Scope,
        emit: impl FnOnce(Vec<W<'static>>, &mut Vec<W<'static>>),
        code: &mut Vec<W<'static>>,
    ) {
        self.notify(self.attributes[scope as usize], 5, false, code, emit);
    }
    pub(super) fn session_id(self, function: u32, code: &mut Vec<W<'static>>) {
        self.notify(self.session_id, 3, false, code, |receiver, code| {
            code.extend(receiver);
            code.extend([W::LocalGet(2), W::LocalGet(1), W::Call(function)]);
        });
    }

    fn notify(
        self,
        global: u32,
        index: u32,
        reverse: bool,
        code: &mut Vec<W<'static>>,
        emit: impl FnOnce(Vec<W<'static>>, &mut Vec<W<'static>>),
    ) {
        let array = self.array;
        // Snapshot the length. A listener added by an attribute callback
        // participates in subsequent notifications only.
        code.extend([
            W::GlobalGet(global),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::GlobalGet(global),
            cast(array),
            W::ArrayLen,
            W::LocalTee(index + 1),
            W::LocalSet(index),
            W::Loop(BlockType::Empty),
        ]);
        let mut receiver = vec![W::GlobalGet(global), cast(array)];
        if reverse {
            receiver.extend([W::LocalGet(index), W::I32Const(1), W::I32Sub]);
        } else {
            receiver.extend([W::LocalGet(index + 1), W::LocalGet(index), W::I32Sub]);
        }
        receiver.push(W::ArrayGet(array));
        emit(receiver, code);
        code.extend([
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(index),
            W::BrIf(0),
            W::End,
            W::End,
        ]);
    }
}

impl Source {
    // A WAR is a closed deployment. Resolve only public concrete listener
    // classes and retain their no-arg constructor and lifecycle callbacks.
    fn construct<R: Read + Seek>(
        self,
        dynamic: DynamicListeners,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let plan = linker.servlet_deployment().unwrap();
        let candidates = if let Some(candidates) = &plan.listeners.candidates {
            candidates.clone()
        } else {
            let callbacks = plan.listener_callbacks.clone();
            let mut candidates = Vec::new();
            let interfaces: Vec<_> = dynamic
                .groups()
                .map(|(api, _)| linker.classes.load_builtin(Builtin::Servlet(api)))
                .collect();
            for name in linker.classes.classpath_class_names() {
                let Ok(id) = linker.classes.load(&name) else {
                    continue;
                };
                if linker.classes.access(id) & (PUBLIC | ABSTRACT) != PUBLIC
                    || !interfaces
                        .iter()
                        .any(|&api| linker.classes.is_assignable(id, api))
                {
                    continue;
                }
                let Some(file) = linker.classes.file(id) else {
                    continue;
                };
                if !file
                    .methods
                    .iter()
                    .any(|m| m.name == "<init>" && m.descriptor == "()V" && m.access & PUBLIC != 0)
                {
                    continue;
                }
                candidates.push(GuestInstance::new(&name, callbacks.as_deref(), linker)?);
            }
            let candidates = std::rc::Rc::new(candidates);
            linker.servlet_deployment().unwrap().listeners.candidates = Some(candidates.clone());
            candidates
        };
        let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
        code.push(W::Block(BlockType::Empty));
        for instance in candidates.iter() {
            let id = instance.class;
            let name = linker.classes.name(id).replace('/', ".");
            match self {
                Self::Class => {
                    code.extend([W::LocalGet(1), W::Call(linker.class_mirror(id).1), W::RefEq])
                }
                Self::Name => code.extend([
                    W::Call(word(&name, linker)),
                    W::LocalGet(1),
                    W::Call(equals),
                ]),
                Self::Instance => unreachable!(),
            }
            code.push(W::If(BlockType::Empty));
            instance.create(2, code);
            code.extend([
                W::I32Const(id as i32),
                W::RefI31,
                W::ArrayNewFixed {
                    array_type_index: dynamic.array,
                    array_size: 2,
                },
                W::LocalSet(1),
                W::Br(1),
                W::End,
            ]);
        }
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalArgumentException),
        ));
        code.push(W::End);
        Ok(())
    }

    pub(in crate::wasm::bytecode::servlet) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        context_settings::check_starting(linker, code);
        let Some(dynamic) = linker
            .servlet_deployment()
            .and_then(|plan| plan.listeners.dynamic)
        else {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalStateException),
            ));
            return Ok(vec![]);
        };
        let invalid = linker.exception(Builtin::IllegalArgumentException);
        match self {
            Self::Instance => code.extend([W::LocalGet(1), W::LocalSet(2)]),
            Self::Name | Self::Class => {
                code.push(W::Block(BlockType::Empty));
                exceptions::open_catch(code);
                self.construct(dynamic, linker, code)?;
                code.push(W::Br(2));
                exceptions::close_catch(code);
                code.push(W::Drop);
                code.extend(exceptions::throw_new(invalid));
                code.push(W::End);
            }
        }
        // ServletContextListener registration closes before contextInitialized.
        let context = linker
            .classes
            .load_builtin(Builtin::Servlet(Class::ContextListener));
        code.extend([W::GlobalGet(dynamic.started), W::LocalGet(2)]);
        linker.type_test(context, code);
        code.extend([W::I32And, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(invalid));
        code.push(W::End);
        if !matches!(self, Self::Instance) {
            dynamic.append(dynamic.managed, 1, code);
        }
        const ACCEPTED: u32 = 5;
        for (api, global) in dynamic.groups() {
            let interface = linker.classes.load_builtin(Builtin::Servlet(api));
            code.push(W::LocalGet(2));
            linker.type_test(interface, code);
            code.extend([
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::LocalSet(ACCEPTED),
            ]);
            dynamic.append(global, 2, code);
            code.push(W::End);
        }
        code.extend([W::LocalGet(ACCEPTED), W::I32Eqz, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(invalid));
        code.push(W::End);
        Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
    }
}
