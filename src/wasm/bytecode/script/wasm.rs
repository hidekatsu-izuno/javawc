//! Guest-facing JSR 223 provider. Only primitive bits and source text cross
//! the boundary into the isolated Wasmtime store.
use super::super::{
    boxing::{self, Primitive},
    standard,
};
use super::*;
use crate::wasm::archive_runtime::Import;
use wasm_encoder::{HeapType, RefType};

pub(super) const HANDLE: ValType = ValType::Ref(RefType::EXTERNREF);
const EMPTY: W<'static> = W::RefNull(HeapType::EXTERN);
const COMPILED: Builtin = Builtin::Script(WasmCompiled);
const WASM: Builtin = Builtin::Script(WasmEngine);
const EVAL: &str = "(Ljavax/script/ScriptContext;)Ljava/lang/Object;";
const NUMBERS: [Primitive; 4] = [
    Primitive::Int,
    Primitive::Long,
    Primitive::Float,
    Primitive::Double,
];

fn text<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.owner == WasmFactory {
        return factory(m, l, c);
    }
    match m.name {
        "createBindings" => {
            new(Builtin::Script(SimpleBindings), 1, l, c)?;
            return Ok(vec![PAYLOAD]);
        }
        "getFactory" => field(class, 1, 0, c),
        "getEngine" => field(class, 0, 0, c),
        "close" => c.extend([W::LocalGet(0), cast(class), EMPTY, store(class, 2)]),
        "getInterface" => c.push(NIL),
        "compile" | "invokeMethod" => return compile(m, l, c),
        "eval" if m.owner == WasmEngine => {
            let desc = if m.desc.starts_with("(Ljava/io/Reader;") {
                "(Ljava/io/Reader;)Ljavax/script/CompiledScript;"
            } else {
                "(Ljava/lang/String;)Ljavax/script/CompiledScript;"
            };
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                call(Builtin::Script(Compilable), "compile", desc, l)?,
                W::LocalGet(2),
                call(Builtin::Script(CompiledScript), "eval", EVAL, l)?,
            ]);
        }
        "eval" | "invokeFunction" => return execute(m.owner == WasmCompiled, class, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn factory<R: Read + Seek>(
    m: Method,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name {
        "getScriptEngine" => {
            new(Builtin::Script(SimpleScriptContext), 1, l, c)?;
            c.extend([
                W::LocalGet(0),
                EMPTY,
                W::StructNew(l.builtin_instance(WASM)),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "getNames" | "getExtensions" | "getMimeTypes" => {
            c.extend([
                text(
                    if m.name == "getMimeTypes" {
                        "application/wasm"
                    } else {
                        "wasm"
                    },
                    l,
                ),
                W::Call(static_call(
                    0,
                    java("java/util/Collections"),
                    "singletonList",
                    "(Ljava/lang/Object;)Ljava/util/List;",
                    l,
                )?),
            ]);
        }
        "getEngineName" => c.push(text("Wasmtime", l)),
        "getLanguageName" => c.push(text("WebAssembly", l)),
        "getEngineVersion" => c.push(text("51", l)),
        "getLanguageVersion" => c.push(text("core", l)),
        "getParameter" => {
            for (key, value) in [
                ("javax.script.name", "wasm"),
                ("javax.script.engine", "Wasmtime"),
                ("javax.script.engine_version", "51"),
                ("javax.script.language", "WebAssembly"),
                ("javax.script.language_version", "core"),
            ] {
                c.extend([
                    text(key, l),
                    W::LocalGet(1),
                    W::Call(l.string_equals()),
                    W::If(BlockType::Empty),
                    text(value, l),
                    W::Return,
                    W::End,
                ]);
            }
            c.push(NIL)
        }
        "getProgram" => {
            c.extend([
                text("\n", l),
                W::LocalGet(1),
                W::Call(static_call(
                    0,
                    Builtin::String,
                    "join",
                    "(Ljava/lang/CharSequence;[Ljava/lang/CharSequence;)Ljava/lang/String;",
                    l,
                )?),
            ]);
        }
        _ => c.push(NIL),
    }
    Ok(vec![])
}

// The caller supplies a Java Exception on the stack.
fn script_error<R: Read + Seek>(
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (class, ctor) = init(
        Builtin::Script(ScriptException),
        "(Ljava/lang/Exception;)V",
        l,
    )?;
    c.extend([
        W::LocalSet(scratch),
        W::StructNewDefault(class),
        W::LocalTee(scratch + 1),
        W::LocalGet(scratch),
        W::Call(ctor),
        W::LocalGet(scratch + 1),
        W::Throw(exceptions::TAG),
    ]);
    Ok(())
}

fn failure<R: Read + Seek>(
    detail: W<'static>,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend(exceptions::new_throwable(
        l.exception(BAD),
        NIL,
        detail,
        false,
    ));
    script_error(scratch, l, c)
}

// Module, instance and result handles all use the same outcome ABI.
fn outcome<R: Read + Seek>(
    slot: u32,
    chars: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalSet(slot + 2),
        W::LocalSet(slot + 1),
        W::LocalSet(slot),
        W::LocalGet(slot + 2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(slot + 2),
        cast(chars),
        W::StructNew(l.runtime_string()),
        W::LocalSet(slot + 2),
    ]);
    failure(W::LocalGet(slot + 2), slot + 2, l, c)?;
    c.push(W::End);
    Ok(())
}

fn compile<R: Read + Seek>(
    m: Method,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let binary = m.name == "invokeMethod";
    let chars = l.classes.load("[C")?;
    let base = if binary { 4 } else { 2 };
    let mut locals = vec![HANDLE, INT, PAYLOAD, PAYLOAD];
    nonnull(1, l, c);
    if binary {
        nonnull(2, l, c);
        for name in ["compile", "eval"] {
            c.extend([text(name, l), W::LocalGet(2), W::Call(l.string_equals())]);
        }
        c.extend([W::I32Or, W::I32Eqz]);
        fail(java("java/lang/NoSuchMethodException"), l, c);
        let bytes = l.classes.load("[B")?;
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(bytes)),
            W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
            W::LocalGet(1),
            cast(bytes),
            W::Else,
        ]);
        let stream = l.classes.load_builtin(Builtin::InputStream);
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(stream)),
            W::I32Eqz,
        ]);
        fail(BAD, l, c);
        read(true, base + 4, l, c)?;
        c.push(W::End);
    } else if m.desc.starts_with("(Ljava/io/Reader;") {
        read(false, base + 4, l, c)?;
    } else {
        c.extend(standard::text(1, l.runtime_string(), chars));
    }
    if binary || m.desc.starts_with("(Ljava/io/Reader;") {
        locals.extend([PAYLOAD, PAYLOAD, INT, INT]);
    }
    c.extend([
        W::RefAsNonNull,
        W::I32Const(i32::from(binary)),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(l.import(Import::ScriptCompile)),
    ]);
    outcome(base, chars, l, c)?;
    c.extend([
        W::LocalGet(0),
        W::LocalGet(base),
        W::LocalGet(base + 1),
        W::StructNew(l.builtin_instance(COMPILED)),
    ]);
    if binary {
        c.extend([
            W::LocalSet(base + 2),
            text("eval", l),
            W::LocalGet(2),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
            W::LocalGet(base + 2),
            call(
                Builtin::Script(CompiledScript),
                "eval",
                "()Ljava/lang/Object;",
                l,
            )?,
            W::Return,
            W::End,
            W::LocalGet(base + 2),
        ]);
    }
    Ok(locals)
}

// Do not close the caller's reader/stream. Grow only up to the source cap
// plus one element, so an oversized input is detected before compilation.
fn read<R: Read + Seek>(
    binary: bool,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (owner, array, desc) = if binary {
        (Builtin::InputStream, "[B", "([BII)I")
    } else {
        (java("java/io/Reader"), "[C", "([CII)I")
    };
    let ty = l.classes.load(array)?;
    let (buf, next, len, n) = (slot, slot + 1, slot + 2, slot + 3);
    let copy = W::ArrayCopy {
        array_type_index_dst: ty,
        array_type_index_src: ty,
    };
    c.push(W::Block(BlockType::Result(ValType::Ref(RefType::ARRAYREF))));
    exceptions::open_catch(c);
    c.extend([
        W::I32Const(4096),
        W::ArrayNewDefault(ty),
        W::LocalSet(buf),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(buf),
        cast(ty),
        W::ArrayLen,
        W::LocalGet(len),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(len),
        W::I32Const(1048576),
        W::I32GtU,
        W::BrIf(2),
        W::LocalGet(len),
        W::I32Const(1048576),
        W::I32Eq,
        W::If(BlockType::Result(INT)),
        W::I32Const(1048577),
        W::Else,
        W::LocalGet(len),
        W::I32Const(2),
        W::I32Mul,
        W::End,
        W::ArrayNewDefault(ty),
        W::LocalTee(next),
        cast(ty),
        W::I32Const(0),
        W::LocalGet(buf),
        cast(ty),
        W::I32Const(0),
        W::LocalGet(len),
        copy.clone(),
        W::LocalGet(next),
        W::LocalSet(buf),
        W::End,
        W::LocalGet(1),
        W::LocalGet(buf),
        W::LocalGet(len),
        W::LocalGet(buf),
        cast(ty),
        W::ArrayLen,
        W::LocalGet(len),
        W::I32Sub,
        call(owner, "read", desc, l)?,
        W::LocalTee(n),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(n),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(java("java/io/IOException"), l, c);
    c.extend([
        W::End,
        W::LocalGet(len),
        W::LocalGet(n),
        W::I32Add,
        W::LocalSet(len),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(len),
        W::ArrayNewDefault(ty),
        W::LocalTee(next),
        cast(ty),
        W::I32Const(0),
        W::LocalGet(buf),
        cast(ty),
        W::I32Const(0),
        W::LocalGet(len),
        copy,
        W::LocalGet(next),
        cast(ty),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(buf));
    let io = l.classes.load_builtin(java("java/io/IOException"));
    l.type_test(io, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(buf),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(buf),
    ]);
    script_error(buf, l, c)?;
    c.push(W::End);
    Ok(())
}

// Locals 3..6 hold the host outcome. A pair of long words per argument
// preserves the exact Wasm type and bits, including signed zero and NaNs.
fn execute<R: Read + Seek>(
    instantiate: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HANDLE_SLOT: u32 = 3;
    const COUNT: u32 = 4;
    const VALUE: u32 = 5;
    const OUTPUT: u32 = 6;
    const INDEX: u32 = 7;
    const BUFFER: u32 = 8;
    const TAG: u32 = 9;
    const BITS: u32 = 10;
    let mut locals = vec![
        HANDLE,
        INT,
        PAYLOAD,
        PAYLOAD,
        INT,
        PAYLOAD,
        INT,
        ValType::I64,
    ];
    if instantiate {
        locals.insert(0, PAYLOAD)
    }
    let chars = l.classes.load("[C")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let longs = l.classes.load("[J")?;
    nonnull(1, l, c);
    if instantiate {
        field(class, 2, 0, c);
    } else {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(INT)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(2),
            cast(objects),
            W::ArrayLen,
            W::End,
        ]);
    }
    c.extend([
        W::LocalTee(COUNT),
        W::I32Const(256),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    failure(text("too many Wasm arguments", l), VALUE, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(COUNT),
        W::I32Const(2),
        W::I32Mul,
        W::ArrayNewDefault(longs),
        W::LocalSet(BUFFER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    if instantiate {
        c.push(W::LocalGet(1));
        field(class, 1, 0, c);
        c.extend([
            W::LocalGet(INDEX),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Call(l.import(Import::ScriptBinding)),
            cast(chars),
            W::StructNew(l.runtime_string()),
            call(
                CONTEXT,
                "getAttribute",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                l,
            )?,
        ]);
    } else {
        c.extend([
            W::LocalGet(2),
            cast(objects),
            W::LocalGet(INDEX),
            W::ArrayGet(objects),
        ]);
    }
    c.extend([W::LocalSet(VALUE), W::Block(BlockType::Empty)]);
    for (index, primitive) in NUMBERS.iter().copied().enumerate() {
        let wrapper = l.classes.load_builtin(java(primitive.wrapper()));
        c.extend([
            W::LocalGet(VALUE),
            W::RefTestNonNull(HeapType::Concrete(wrapper)),
            W::If(BlockType::Empty),
            W::I32Const(index as i32 + 1),
            W::LocalSet(TAG),
        ]);
        c.extend(boxing::load_value(wrapper, VALUE));
        match primitive {
            Primitive::Int => c.push(W::I64ExtendI32S),
            Primitive::Float => c.extend([W::I32ReinterpretF32, W::I64ExtendI32U]),
            Primitive::Double => c.push(W::I64ReinterpretF64),
            _ => {}
        }
        c.extend([W::LocalSet(BITS), W::Br(1), W::End]);
    }
    failure(
        text(
            if instantiate {
                "missing or non-numeric Wasm binding"
            } else {
                "unsupported Wasm argument"
            },
            l,
        ),
        VALUE,
        l,
        c,
    )?;
    c.push(W::End);
    for offset in [0, 1] {
        c.extend([
            W::LocalGet(BUFFER),
            cast(longs),
            W::LocalGet(INDEX),
            W::I32Const(2),
            W::I32Mul,
        ]);
        if offset == 0 {
            c.extend([W::LocalGet(TAG), W::I64ExtendI32U])
        } else {
            c.extend([W::I32Const(1), W::I32Add, W::LocalGet(BITS)])
        }
        c.push(W::ArraySet(longs));
    }
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if instantiate {
        field(class, 1, 0, c);
        c.push(W::RefNull(RefType::ARRAYREF.heap_type));
    } else {
        field(class, 2, 0, c);
        c.extend(standard::text(1, l.runtime_string(), chars));
    }
    c.extend([
        W::LocalGet(BUFFER),
        cast(longs),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(l.import(Import::ScriptExecute)),
    ]);
    outcome(HANDLE_SLOT, chars, l, c)?;
    if instantiate {
        field(class, 0, 0, c);
        let engine = l.classes.load_builtin(WASM);
        c.extend([
            cast(engine),
            W::LocalGet(HANDLE_SLOT),
            store(engine, 2),
            NIL,
        ]);
        return Ok(locals);
    }
    c.extend([W::LocalGet(COUNT), W::I32Const(0), W::I32LtS]);
    fail(Builtin::NoSuchMethodException, l, c);
    c.extend([
        W::LocalGet(COUNT),
        W::I32Eqz,
        W::If(BlockType::Empty),
        NIL,
        W::Return,
        W::End,
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        l.new_array(objects),
        W::LocalSet(OUTPUT),
        W::End,
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Loop(BlockType::Empty),
        W::LocalGet(HANDLE_SLOT),
        W::LocalGet(INDEX),
        W::Call(l.import(Import::ScriptResult)),
        W::LocalSet(BITS),
        W::LocalSet(TAG),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for (index, primitive) in NUMBERS.iter().copied().enumerate() {
        c.extend([
            W::LocalGet(TAG),
            W::I32Const(index as i32 + 1),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(BITS),
        ]);
        match primitive {
            Primitive::Int => c.push(W::I32WrapI64),
            Primitive::Float => c.extend([W::I32WrapI64, W::F32ReinterpretI32]),
            Primitive::Double => c.push(W::F64ReinterpretI64),
            _ => {}
        }
        c.extend([
            W::Call(static_call(
                class,
                java(primitive.wrapper()),
                "valueOf",
                &primitive.factory_descriptor(),
                l,
            )?),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([
        W::Unreachable,
        W::End,
        W::LocalSet(VALUE),
        W::LocalGet(COUNT),
        W::I32Const(1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::Return,
        W::End,
        W::LocalGet(OUTPUT),
        cast(objects),
        W::LocalGet(INDEX),
        W::LocalGet(VALUE),
        W::ArraySet(objects),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(INDEX),
        W::LocalGet(COUNT),
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(OUTPUT),
    ]);
    Ok(locals)
}
