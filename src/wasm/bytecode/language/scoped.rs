//! ScopedValue bindings live on the Java thread, across scheduler suspension.
use super::*;
use crate::wasm::bytecode::{
    documents::{cast, field, nonnull, virtual_call},
    link::NULL_REF,
    sam::{self, Sam},
    threads,
};

const KEY: Builtin = Builtin::Language(Class::ScopedValue);
const CARRIER: Builtin = Builtin::Language(Class::ScopedCarrier);
const WHERE: &str = "(Ljava/lang/ScopedValue;Ljava/lang/Object;)Ljava/lang/ScopedValue$Carrier;";
const CALL: &str = "(Ljava/lang/ScopedValue$CallableOp;)Ljava/lang/Object;";
const LEGACY_CALL: &str = "(Ljava/util/concurrent/Callable;)Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/ScopedValue;)Ljava/lang/Object;";
const SUPPLY: &str = "(Ljava/util/function/Supplier;)Ljava/lang/Object;";
const KEY_FIELD: u32 = 0;
const VALUE_FIELD: u32 = 1;
const PREVIOUS: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Action {
    Run,
    Call,
    Callable,
    Supply,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New,
    Hash,
    Where(bool),
    Get,
    Bound,
    Fallback,
    Throw,
    CarrierGet,
    Invoke(Action, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::ScopedValue, "newInstance", "()Ljava/lang/ScopedValue;") => Self::New,
        (Class::ScopedValue, "hashCode", "()I") => Self::Hash,
        (Class::ScopedValue | Class::ScopedCarrier, "where", WHERE) => Self::Where(class == Class::ScopedValue),
        (Class::ScopedValue, "get", "()Ljava/lang/Object;") => Self::Get,
        (Class::ScopedValue, "isBound", "()Z") => Self::Bound,
        (Class::ScopedValue, "orElse", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::Fallback,
        (Class::ScopedValue, "orElseThrow", SUPPLY) => Self::Throw,
        (Class::ScopedCarrier, "get", GET) => Self::CarrierGet,
        (Class::ScopedCarrier, "run", "(Ljava/lang/Runnable;)V") => Self::Invoke(Action::Run,false),
        (Class::ScopedCarrier, "call", CALL) => Self::Invoke(Action::Call,false),
        (Class::ScopedCarrier, "call", LEGACY_CALL) => Self::Invoke(Action::Callable,false),
        (Class::ScopedCarrier, "get", SUPPLY) => Self::Invoke(Action::Supply,false),
        (Class::ScopedValue, "runWhere", "(Ljava/lang/ScopedValue;Ljava/lang/Object;Ljava/lang/Runnable;)V") => Self::Invoke(Action::Run,true),
        (Class::ScopedValue, "callWhere", "(Ljava/lang/ScopedValue;Ljava/lang/Object;Ljava/util/concurrent/Callable;)Ljava/lang/Object;") => Self::Invoke(Action::Callable,true),
        (Class::ScopedValue, "getWhere", "(Ljava/lang/ScopedValue;Ljava/lang/Object;Ljava/util/function/Supplier;)Ljava/lang/Object;") => Self::Invoke(Action::Supply,true),
    }

    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        match owner {
            Builtin::Language(c @ (Class::ScopedValue | Class::ScopedCarrier)) => Some(c),
            _ => None,
        }
        .into_iter()
        .flat_map(Self::operation_signatures)
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Invoke(Action::Call, _)) {
            25
        } else {
            21
        }
    }

    pub(in crate::wasm::bytecode) fn preview_only(self) -> bool {
        matches!(
            self,
            Self::Invoke(_, true) | Self::Invoke(Action::Callable | Action::Supply, _)
        )
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::New | Self::Where(true) | Self::Invoke(_, true)) {
            STATIC
        } else {
            0
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::New => code.push(W::StructNewDefault(linker.builtin_instance(KEY))),
            Self::Hash => {
                let hash = linker.call(
                    OBJECT,
                    &MethodRef {
                        class: Builtin::System.name().into(),
                        name: "identityHashCode".into(),
                        descriptor: "(Ljava/lang/Object;)I".into(),
                    },
                    false,
                )?;
                code.extend([W::LocalGet(0), W::Call(hash)]);
            }
            Self::Where(first) => bind(first, linker, code),
            Self::Invoke(action, direct) => return invoke(action, direct, linker, code),
            _ => return lookup(self, linker, code),
        }
        Ok(vec![])
    }
}

fn bind<R: Read + Seek>(first: bool, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let key = u32::from(!first);
    nonnull(key, linker, code);
    code.extend([
        W::LocalGet(key),
        W::LocalGet(key + 1),
        if first {
            W::RefNull(NULL_REF)
        } else {
            W::LocalGet(0)
        },
        W::StructNew(linker.builtin_instance(CARRIER)),
    ]);
}

fn supplier() -> Sam {
    Sam::by_name("java/util/function/Supplier").expect("Supplier")
}

fn callback<R: Read + Seek>(sam: Sam, linker: &mut Linker<R>) -> Result<u32> {
    virtual_call(Builtin::Sam(sam), sam.method, sam.descriptor, linker)
}

// Each frame pairs an immutable carrier with the previous dynamic scope.
// A carrier can therefore be entered recursively and from different threads.
fn invoke<R: Read + Seek>(
    action: Action,
    direct: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let task = if direct { 2 } else { 1 };
    let thread = task + 1;
    let outer = thread + 1;
    let result = outer + 1;
    let frame = linker.classes.load("[Ljava/lang/Object;")?;
    let ty = linker.classes.load_builtin(Builtin::Thread);
    let target = callback(
        match action {
            Action::Run => sam::RUNNABLE,
            Action::Call => sam::SCOPED_CALLABLE,
            Action::Callable => sam::CALLABLE,
            Action::Supply => supplier(),
        },
        linker,
    )?;
    nonnull(task, linker, code);
    code.extend([W::Call(linker.current_thread()), W::LocalSet(thread)]);
    field(ty, threads::SCOPED_BINDINGS, thread, code);
    code.push(W::LocalSet(outer));
    let structured = linker.classes.target_release() >= 25;
    if structured {
        // A fresh thread and a thread restored to empty bindings have distinct
        // snapshot identities. Thread.start checks that identity on each fork.
        code.extend([
            W::LocalGet(outer),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(2),
            W::ArrayNewDefault(frame),
            W::LocalSet(outer),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(thread), cast(ty)]);
    if direct {
        bind(true, linker, code);
    } else {
        code.push(W::LocalGet(0));
    }
    code.extend([
        W::LocalGet(outer),
        W::ArrayNewFixed {
            array_type_index: frame,
            array_size: 2,
        },
        W::StructSet {
            struct_type_index: ty,
            field_index: threads::SCOPED_BINDINGS,
        },
    ]);
    let failure = result + 1;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(task), W::Call(target)]);
    if !matches!(action, Action::Run) {
        code.push(W::LocalSet(result));
    }
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([W::LocalSet(failure), W::End]);
    if structured {
        code.extend([W::RefNull(NULL_REF), W::Call(linker.drain_task_scopes())]);
    }
    threads::store(
        ty,
        thread,
        threads::SCOPED_BINDINGS,
        W::LocalGet(outer),
        code,
    );
    if structured {
        let violation = linker.exception(Builtin::StructureViolation);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(failure),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(violation));
        code.extend([
            W::End,
            W::LocalGet(failure),
            W::StructNewDefault(violation),
            W::Call(virtual_call(
                Builtin::Throwable,
                "addSuppressed",
                "(Ljava/lang/Throwable;)V",
                linker,
            )?),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(failure),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if !matches!(action, Action::Run) {
        code.push(W::LocalGet(result));
    }
    Ok(vec![PAYLOAD; 4])
}

fn lookup<R: Read + Seek>(
    method: Method,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let carrier = linker.classes.load_builtin(CARRIER);
    let direct = matches!(method, Method::CarrierGet);
    let key = u32::from(direct);
    let cursor = if matches!(method, Method::Get | Method::Bound) {
        1
    } else {
        2
    };
    let scope = cursor + 1;
    let modern = linker.classes.target_release() >= 25;
    if direct || matches!(method, Method::Throw) || (modern && matches!(method, Method::Fallback)) {
        nonnull(1, linker, code);
    }
    let frame = linker.classes.load("[Ljava/lang/Object;")?;
    if direct {
        code.extend([W::LocalGet(0), W::LocalSet(cursor)]);
    } else {
        let thread = linker.classes.load_builtin(Builtin::Thread);
        code.extend([
            W::Call(linker.current_thread()),
            cast(thread),
            W::StructGet {
                struct_type_index: thread,
                field_index: threads::SCOPED_BINDINGS,
            },
            W::LocalSet(scope),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(scope),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(scope),
            cast(frame),
            W::I32Const(0),
            W::ArrayGet(frame),
            W::LocalSet(cursor),
        ]);
    }
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(carrier, KEY_FIELD, cursor, code);
    code.extend([W::LocalGet(key), W::RefEq, W::If(BlockType::Empty)]);
    if matches!(method, Method::Bound) {
        code.push(W::I32Const(1));
    } else {
        field(carrier, VALUE_FIELD, cursor, code);
    }
    code.extend([W::Return, W::End]);
    field(carrier, PREVIOUS, cursor, code);
    code.extend([W::LocalSet(cursor), W::Br(1), W::End, W::End]);
    if !direct {
        code.extend([
            W::LocalGet(scope),
            cast(frame),
            W::I32Const(1),
            W::ArrayGet(frame),
            W::LocalSet(scope),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    match method {
        Method::Bound => code.push(W::I32Const(0)),
        Method::Fallback => code.push(W::LocalGet(1)),
        Method::Throw => {
            code.extend([W::LocalGet(1), W::Call(callback(supplier(), linker)?)]);
            let throwable = linker.classes.load_builtin(Builtin::Throwable);
            linker.checked_cast(throwable, cursor, code);
            exceptions::check_nonnull(
                code,
                cursor,
                linker.exception(Builtin::NullPointerException),
            );
            code.push(W::Throw(exceptions::TAG));
        }
        _ => {
            let error = linker.exception(Builtin::NoSuchElementException);
            if modern {
                let text = if direct {
                    "No mapping present"
                } else {
                    "ScopedValue not bound"
                };
                exceptions::throw_new_with_message(
                    error,
                    W::Call(super::super::concat::word(text, linker)),
                    code,
                );
            } else {
                code.extend(exceptions::throw_new(error));
            }
        }
    }
    Ok(vec![PAYLOAD; 2])
}

pub(in crate::wasm::bytecode) fn signature(
    owner: &str,
    name: &str,
    desc: &str,
) -> Option<&'static str> {
    Some(match (owner, name, desc) {
        ("java/lang/ScopedValue" | "java/lang/ScopedValue$Carrier", "where", WHERE) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/ScopedValue<TT;>;TT;)Ljava/lang/ScopedValue$Carrier;"
        }
        ("java/lang/ScopedValue", "newInstance", _) => {
            "<T:Ljava/lang/Object;>()Ljava/lang/ScopedValue<TT;>;"
        }
        ("java/lang/ScopedValue", "get", _) => "()TT;",
        ("java/lang/ScopedValue", "orElse", _) => "(TT;)TT;",
        ("java/lang/ScopedValue", "orElseThrow", _) => {
            "<X:Ljava/lang/Throwable;>(Ljava/util/function/Supplier<+TX;>;)TT;^TX;"
        }
        ("java/lang/ScopedValue$Carrier", "get", GET) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/ScopedValue<TT;>;)TT;"
        }
        ("java/lang/ScopedValue$Carrier", "call", CALL) => {
            "<R:Ljava/lang/Object;X:Ljava/lang/Throwable;>(Ljava/lang/ScopedValue$CallableOp<+TR;TX;>;)TR;^TX;"
        }
        ("java/lang/ScopedValue$CallableOp", "call", _) => "()TT;^TX;",
        ("java/lang/ScopedValue$Carrier", "call", LEGACY_CALL) => {
            "<R:Ljava/lang/Object;>(Ljava/util/concurrent/Callable<+TR;>;)TR;"
        }
        ("java/lang/ScopedValue$Carrier", "get", SUPPLY) => {
            "<R:Ljava/lang/Object;>(Ljava/util/function/Supplier<+TR;>;)TR;"
        }
        ("java/lang/ScopedValue", "runWhere", _) => {
            "<T:Ljava/lang/Object;>(Ljava/lang/ScopedValue<TT;>;TT;Ljava/lang/Runnable;)V"
        }
        ("java/lang/ScopedValue", "getWhere", _) => {
            "<T:Ljava/lang/Object;R:Ljava/lang/Object;>(Ljava/lang/ScopedValue<TT;>;TT;Ljava/util/function/Supplier<+TR;>;)TR;"
        }
        ("java/lang/ScopedValue", "callWhere", _) => {
            "<T:Ljava/lang/Object;R:Ljava/lang/Object;>(Ljava/lang/ScopedValue<TT;>;TT;Ljava/util/concurrent/Callable<+TR;>;)TR;"
        }
        _ => return None,
    })
}
