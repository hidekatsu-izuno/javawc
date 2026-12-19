//! java.util.spi defaults on archive-defined providers.
use super::*;
use crate::wasm::bytecode::{
    collections::{self, Class as C},
    instant::static_call,
};
use W::*;
const E: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;

pub(super) fn currency<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    nonnull(2, l, c);
    let len = virtual_call(Builtin::String, "length", "()I", l)?;
    let char_at = virtual_call(Builtin::String, "charAt", "(I)C", l)?;
    c.extend([Block(E), LocalGet(1), Call(len), I32Const(3), I32Ne, If(E)]);
    let bad = concat::word(
        "The currencyCode is not in the form of three upper-case letters.",
        l,
    );
    let illegal = l.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(illegal, Call(bad), c);
    c.push(End);
    for idx in 0..3 {
        c.extend([
            LocalGet(1),
            I32Const(idx),
            Call(char_at),
            I32Const(65),
            I32Sub,
            I32Const(25),
            I32GtU,
            If(E),
        ]);
        exceptions::throw_new_with_message(illegal, Call(bad), c);
        c.push(End);
    }
    c.push(End);
    // A parent of any advertised locale is also a valid display locale.
    let control = Builtin::Collections(C::BundleControl);
    let formats = l.object_constant(control, "FORMAT_DEFAULT");
    let array = l.classes.load("[Ljava/util/Locale;")?;
    c.extend([
        Call(l.initialize(formats.owner)),
        GlobalGet(formats.index),
        Call(static_call(
            class,
            control,
            "getNoFallbackControl",
            "(Ljava/util/List;)Ljava/util/ResourceBundle$Control;",
            l,
        )?),
        LocalSet(3),
        LocalGet(0),
        Call(virtual_call(
            LocaleServiceProvider.builtin(),
            "getAvailableLocales",
            "()[Ljava/util/Locale;",
            l,
        )?),
        LocalSet(4),
    ]);
    nonnull(4, l, c);
    c.extend([
        Block(E),
        Loop(E),
        LocalGet(5),
        LocalGet(4),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(3),
        Call(concat::word("", l)),
        LocalGet(4),
        cast(array),
        LocalGet(5),
        ArrayGet(array),
        Call(virtual_call(
            control,
            "getCandidateLocales",
            "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/List;",
            l,
        )?),
        LocalGet(2),
        Call(virtual_call(
            Builtin::Collections(C::List),
            "contains",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        If(E),
        RefNull(NULL_REF),
        Return,
        End,
        LocalGet(5),
        I32Const(1),
        I32Add,
        LocalSet(5),
        Br(0),
        End,
        End,
    ]);
    exceptions::throw_new_with_message(
        illegal,
        Call(concat::word("The locale is not available", l)),
        c,
    );
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}
pub(super) fn empty<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    c.push(Call(static_call(
        class,
        Builtin::by_name("java/util/Optional").unwrap(),
        "empty",
        "()Ljava/util/Optional;",
        l,
    )?));
    Ok(Vec::new())
}
pub(super) fn find<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    let loader = Builtin::by_name("java/util/ServiceLoader").unwrap();
    let iter = Builtin::Collections(C::Iterator);
    c.extend([
        Call(l.class_mirror(class).1),
        Call(static_call(
            class,
            Builtin::ClassLoader,
            "getSystemClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        Call(static_call(
            class,
            loader,
            "load",
            "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
            l,
        )?),
        Call(virtual_call(
            loader,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(1),
        Block(E),
        Loop(E),
        LocalGet(1),
        Call(virtual_call(iter, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(1),
        Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        LocalTee(2),
        Call(virtual_call(ToolProvider.builtin(), "name", STRING, l)?),
        LocalGet(0),
        Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        If(E),
        LocalGet(2),
        Call(static_call(
            class,
            Builtin::by_name("java/util/Optional").unwrap(),
            "of",
            "(Ljava/lang/Object;)Ljava/util/Optional;",
            l,
        )?),
        Return,
        End,
        Br(0),
        End,
        End,
    ]);
    empty(class, l, c)?;
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn run<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    for i in 1..=3 {
        nonnull(i, l, c);
    }
    let arr = l.classes.load("[Ljava/lang/String;")?;
    c.extend([
        Block(E),
        Loop(E),
        LocalGet(4),
        LocalGet(3),
        cast(arr),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(3),
        cast(arr),
        LocalGet(4),
        ArrayGet(arr),
        LocalSet(5),
    ]);
    nonnull(5, l, c);
    c.extend([
        LocalGet(4),
        I32Const(1),
        I32Add,
        LocalSet(4),
        Br(0),
        End,
        End,
    ]);
    let writer = Builtin::by_name("java/io/PrintWriter").unwrap();
    let (w, init) = collections::constructor(class, writer, "(Ljava/io/OutputStream;)V", l)?;
    for arg in [1, 2] {
        c.extend([
            StructNewDefault(w),
            LocalTee(arg + 4),
            LocalGet(arg),
            Call(init),
        ]);
    }
    let flush = virtual_call(writer, "flush", "()V", l)?;
    // Nested finally blocks ensure stderr flushes even if stdout.flush fails.
    for _ in 0..2 {
        c.push(Block(E));
        exceptions::open_catch(c);
    }
    c.extend([
        LocalGet(0),
        LocalGet(5),
        LocalGet(6),
        LocalGet(3),
        Call(virtual_call(
            ToolProvider.builtin(),
            "run",
            "(Ljava/io/PrintWriter;Ljava/io/PrintWriter;[Ljava/lang/String;)I",
            l,
        )?),
        LocalSet(4),
    ]);
    for local in [5, 6] {
        c.push(Br(2));
        exceptions::close_catch(c);
        c.extend([
            LocalGet(local),
            Call(flush),
            Throw(TAG),
            End,
            LocalGet(local),
            Call(flush),
        ]);
    }
    c.push(LocalGet(4));
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}
