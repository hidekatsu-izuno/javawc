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
const KEY_HASH: u32 = 0;
const KEY_BITS: u32 = 1;
const CHAIN_BITS: u32 = 3;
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
            Self::New => return new_key(linker, code),
            Self::Hash => field(linker.classes.load_builtin(KEY), KEY_HASH, 0, code),
            Self::Where(first) => bind(first, linker, code),
            Self::Invoke(action, direct) => return invoke(action, direct, linker, code),
            _ => return lookup(self, linker, code),
        }
        Ok(vec![])
    }
}

// OpenJDK uses two distinct cache slots per key. The nonzero xorshift
// state also lets zero represent a not-yet-initialized store.
fn new_key<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use super::super::{concat::word, instant::static_call};
    const HASH: u32 = 0;
    const SIZE: u32 = 1;
    const TEXT: u32 = 2;
    let key = linker.builtin_instance(KEY);
    let state = linker.builtin_global("java/lang/ScopedValue/nextKey", Value::Int);
    let mask = linker.scoped_slot_mask();
    let throwable = linker.classes.load_builtin(Builtin::Throwable);
    let failure =
        linker.builtin_global("java/lang/ScopedValue$Cache/failure", Value::Ref(throwable));
    code.extend([
        W::GlobalGet(state),
        W::LocalTee(HASH),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(failure),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::NoClassDefFoundError),
        W::GlobalGet(failure),
        W::Call(word(
            "Could not initialize class java.lang.ScopedValue$Cache",
            linker,
        )),
        true,
    ));
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::Call(word("java.lang.ScopedValue.cacheSize", linker)),
        W::Call(static_call(
            key,
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(16),
        W::Else,
        W::LocalGet(TEXT),
        W::Call(static_call(
            key,
            Builtin::Wrapper(Primitive::Int),
            "parseInt",
            "(Ljava/lang/String;)I",
            linker,
        )?),
        W::End,
        W::LocalSet(SIZE),
    ]);
    let (init, stderr) = linker.standard_error();
    let println = virtual_call(
        Builtin::PrintStream,
        "println",
        "(Ljava/lang/String;)V",
        linker,
    )?;
    for (index, message) in [
        "java.lang.ScopedValue.cacheSize is out of range: is ",
        "java.lang.ScopedValue.cacheSize must be an integer power of 2: is ",
    ]
    .into_iter()
    .enumerate()
    {
        if index == 0 {
            code.extend([
                W::LocalGet(SIZE),
                W::I32Const(2),
                W::I32Sub,
                W::I32Const(14),
                W::I32GtU,
            ]);
        } else {
            code.extend([
                W::LocalGet(SIZE),
                W::LocalGet(SIZE),
                W::I32Const(1),
                W::I32Sub,
                W::I32And,
            ]);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::I32Const(16),
            W::LocalSet(SIZE),
            W::Call(init),
            W::GlobalGet(stderr),
            W::Call(word(message, linker)),
            W::LocalGet(TEXT),
            W::Call(linker.concatenate_strings(2)),
            W::Call(println),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(SIZE),
        W::I32Const(1),
        W::I32Sub,
        W::GlobalSet(mask),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    // Cache initialization runs once, even if the property is fixed later.
    code.extend([
        W::LocalTee(TEXT),
        W::Call(linker.save_initialization_error()),
        W::GlobalSet(failure),
        W::LocalGet(TEXT),
        W::RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::Error),
        )),
        W::If(BlockType::Empty),
        W::LocalGet(TEXT),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ExceptionInInitializerError),
        W::LocalGet(TEXT),
        W::RefNull(NULL_REF),
        true,
    ));
    code.extend([
        W::Throw(exceptions::TAG),
        W::End,
        W::I32Const(0xf0f0_f0f0u32 as i32),
        W::LocalSet(HASH),
        W::End,
        W::Loop(BlockType::Empty),
    ]);
    for (count, shift) in [(12, W::I32ShrU), (9, W::I32Shl), (23, W::I32ShrU)] {
        code.extend([
            W::LocalGet(HASH),
            W::LocalGet(HASH),
            W::I32Const(count),
            shift,
            W::I32Xor,
            W::LocalSet(HASH),
        ]);
    }
    code.extend([
        W::LocalGet(HASH),
        W::LocalGet(HASH),
        W::I32Const(4),
        W::I32ShrU,
        W::I32Xor,
        W::GlobalGet(mask),
        W::I32And,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(HASH),
        W::GlobalSet(state),
        W::LocalGet(HASH),
        // The two low nibbles select one bit in each half of a 32-bit mask.
        W::I32Const(1),
        W::LocalGet(HASH),
        W::I32Const(15),
        W::I32And,
        W::I32Shl,
        W::I32Const(1 << 16),
        W::LocalGet(HASH),
        W::I32Const(4),
        W::I32ShrU,
        W::I32Const(15),
        W::I32And,
        W::I32Shl,
        W::I32Or,
        W::StructNew(key),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn bind<R: Read + Seek>(first: bool, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let key = u32::from(!first);
    nonnull(key, linker, code);
    let carrier = linker.builtin_instance(CARRIER);
    code.extend([
        W::LocalGet(key),
        W::LocalGet(key + 1),
        if first {
            W::RefNull(NULL_REF)
        } else {
            W::LocalGet(0)
        },
    ]);
    field(linker.classes.load_builtin(KEY), KEY_BITS, key, code);
    if !first {
        field(carrier, CHAIN_BITS, 0, code);
        code.push(W::I32Or);
    }
    code.push(W::StructNew(carrier));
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
    let structured = linker.classes.target_release() >= 21;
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
    let cache = failure + 1;
    let bits = cache + 1;
    let remaining = bits + 1;
    let mask = linker.scoped_slot_mask();
    if direct {
        field(linker.classes.load_builtin(KEY), KEY_BITS, 0, code);
    } else {
        field(linker.classes.load_builtin(CARRIER), CHAIN_BITS, 0, code);
    }
    code.push(W::LocalSet(bits));
    invalidate(ty, thread, frame, mask, bits, remaining, cache, code);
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
    invalidate(ty, thread, frame, mask, bits, remaining, cache, code);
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
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}

// Entries refer to immutable carrier nodes. A cached null value therefore
// remains distinguishable from an empty slot. Invalidation on both edges
// of a scope prevents retaining a node after its binding goes out of scope.
fn invalidate(
    thread: u32,
    owner: u32,
    array: u32,
    mask: u32,
    bits: u32,
    remaining: u32,
    cache: u32,
    code: &mut Vec<W<'static>>,
) {
    field(thread, threads::SCOPED_CACHE, owner, code);
    code.extend([
        W::LocalTee(cache),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(bits),
        W::LocalGet(bits),
        W::I32Const(16),
        W::I32ShrU,
        W::I32Or,
        W::I32Const(0xffff),
        W::I32And,
        W::LocalSet(remaining),
        W::Loop(BlockType::Empty),
        W::LocalGet(cache),
        cast(array),
        W::LocalGet(remaining),
        W::I32Ctz,
        W::GlobalGet(mask),
        W::I32And,
        W::RefNull(NULL_REF),
        W::ArraySet(array),
        W::LocalGet(remaining),
        W::LocalGet(remaining),
        W::I32Const(1),
        W::I32Sub,
        W::I32And,
        W::LocalTee(remaining),
        W::BrIf(0),
        W::End,
        W::End,
    ]);
}

struct Cache {
    thread: u32,
    array: u32,
    mask: u32,
    owner: u32,
    entries: u32,
    first: u32,
    second: u32,
}

impl Cache {
    fn probe(
        &self,
        key_type: u32,
        carrier: u32,
        cursor: u32,
        bound: bool,
        code: &mut Vec<W<'static>>,
    ) {
        for slot in [self.first, self.second] {
            field(key_type, KEY_HASH, 0, code);
            if slot == self.second {
                code.extend([W::I32Const(4), W::I32ShrU]);
            }
            code.extend([W::GlobalGet(self.mask), W::I32And, W::LocalSet(slot)]);
        }
        field(self.thread, threads::SCOPED_CACHE, self.owner, code);
        code.extend([
            W::LocalTee(self.entries),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        for slot in [self.first, self.second] {
            code.extend([
                W::LocalGet(self.entries),
                cast(self.array),
                W::LocalGet(slot),
                W::ArrayGet(self.array),
                W::LocalTee(cursor),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            field(carrier, KEY_FIELD, cursor, code);
            code.extend([W::LocalGet(0), W::RefEq, W::If(BlockType::Empty)]);
            if bound {
                code.push(W::I32Const(1));
            } else {
                field(carrier, VALUE_FIELD, cursor, code);
            }
            code.extend([W::Return, W::End, W::End]);
        }
        code.push(W::End);
    }

    fn remember(&self, cursor: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(self.entries),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::GlobalGet(self.mask),
            W::I32Const(1),
            W::I32Add,
            W::ArrayNewDefault(self.array),
            W::LocalSet(self.entries),
        ]);
        threads::store(
            self.thread,
            self.owner,
            threads::SCOPED_CACHE,
            W::LocalGet(self.entries),
            code,
        );
        // Prefer an empty primary slot, otherwise replace the secondary.
        code.extend([
            W::End,
            W::LocalGet(self.entries),
            cast(self.array),
            W::LocalGet(self.first),
            W::LocalGet(self.second),
            W::LocalGet(self.entries),
            cast(self.array),
            W::LocalGet(self.first),
            W::ArrayGet(self.array),
            W::RefIsNull,
            W::Select,
            W::LocalGet(cursor),
            W::ArraySet(self.array),
        ]);
    }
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
    let bits = scope + 1;
    let modern = linker.classes.target_release() >= 25;
    if direct || matches!(method, Method::Throw) || (modern && matches!(method, Method::Fallback)) {
        nonnull(1, linker, code);
    }
    let frame = linker.classes.load("[Ljava/lang/Object;")?;
    field(linker.classes.load_builtin(KEY), KEY_BITS, key, code);
    code.push(W::LocalSet(bits));
    let cache = (!direct).then(|| Cache {
        thread: linker.classes.load_builtin(Builtin::Thread),
        array: frame,
        mask: linker.scoped_slot_mask(),
        owner: bits + 1,
        entries: bits + 2,
        first: bits + 3,
        second: bits + 4,
    });
    if let Some(cache) = &cache {
        code.extend([W::Call(linker.current_thread()), W::LocalSet(cache.owner)]);
        cache.probe(
            linker.classes.load_builtin(KEY),
            carrier,
            cursor,
            matches!(method, Method::Bound),
            code,
        );
        field(cache.thread, threads::SCOPED_BINDINGS, cache.owner, code);
        code.extend([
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
    } else {
        code.extend([W::LocalGet(0), W::LocalSet(cursor)]);
    }
    code.extend([
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    // A failed mask test rules out the rest of this chain. A match
    // still requires reference identity because different keys can collide.
    field(carrier, CHAIN_BITS, cursor, code);
    code.extend([
        W::LocalGet(bits),
        W::I32And,
        W::LocalGet(bits),
        W::I32Ne,
        W::BrIf(0),
    ]);
    field(carrier, KEY_FIELD, cursor, code);
    code.extend([W::LocalGet(key), W::RefEq, W::If(BlockType::Empty)]);
    if let Some(cache) = &cache {
        cache.remember(cursor, code);
    }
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
    let mut locals = vec![PAYLOAD, PAYLOAD, ValType::I32];
    if !direct {
        locals.extend([PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
    }
    Ok(locals)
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
