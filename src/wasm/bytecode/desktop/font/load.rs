//! Stream ownership and Java Font construction for individual faces and collections.
use super::*;
use crate::wasm::bytecode::{NIL, collections};
use W::*;
const EMPTY: BlockType = BlockType::Empty;

fn face<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([LocalGet(slot), RefAsNonNull]);
    name(l, c)?;
    c.extend([
        I32Const(0),
        F32Const(1f32.into()),
        LocalGet(slot),
        I32Const(1),
        NIL,
        NIL,
        I32Const(1),
        F32Const(0f32.into()), F32Const(0f32.into()),
        I32Const(0),
        I32Const(0),
        StructNew(l.builtin_instance(Builtin::Desktop(Font))),
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    all: bool,
    file: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = u32::from(!all);
    if !all {
        c.extend([LocalGet(0), I32Const(1), I32GtU]);
        fail(Builtin::IllegalArgumentException, l, c);
    }
    nonnull(input, l, c);
    if file {
        let stream = input + 1;
        let (ty, init) = collections::constructor(
            class,
            Builtin::by_name("java/io/FileInputStream").unwrap(),
            "(Ljava/io/File;)V",
            l,
        )?;
        let close = virtual_call(Builtin::InputStream, "close", "()V", l)?;
        c.extend([
            StructNewDefault(ty),
            LocalTee(stream),
            LocalGet(input),
            Call(init),
            Block(EMPTY),
        ]);
        exceptions::open_catch(c);
        let (method, desc) = if all {
            ("createFonts", "(Ljava/io/InputStream;)[Ljava/awt/Font;")
        } else {
            c.push(LocalGet(0));
            ("createFont", "(ILjava/io/InputStream;)Ljava/awt/Font;")
        };
        c.extend([
            LocalGet(stream),
            Call(static_call(class, Builtin::Desktop(Font), method, desc, l)?),
            LocalSet(input),
            Br(2),
        ]);
        exceptions::close_catch(c);
        c.extend([
            LocalGet(stream),
            Call(close),
            Throw(exceptions::TAG),
            End,
            LocalGet(stream),
            Call(close),
            LocalGet(input),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    read_stream(input, input + 1, false, l, c)?;
    if !all {
        c.extend([
            LocalGet(0),
            Call(l.import(Import::FontLoad)),
            LocalTee(3),
            RefIsNull,
        ]);
        fail(Builtin::Desktop(FontFormatException), l, c);
        face(3, l, c)?;
        return Ok(vec![PAYLOAD, EXT, ValType::I32]);
    }
    let array = l.classes.load("[Ljava/awt/Font;")?;
    c.extend([
        Call(l.import(Import::FontCollection)),
        LocalSet(3),
        LocalSet(2),
        LocalGet(3),
        I32Eqz,
    ]);
    fail(Builtin::Desktop(FontFormatException), l, c);
    c.extend([
        LocalGet(3),
        ArrayNewDefault(array),
        LocalSet(1),
        Loop(EMPTY),
        LocalGet(2),
        RefAsNonNull,
        LocalGet(4),
        Call(l.import(Import::FontFaceAt)),
        LocalSet(5),
        LocalGet(1),
        cast(array),
        LocalGet(4),
    ]);
    face(5, l, c)?;
    c.extend([
        ArraySet(array),
        LocalGet(4),
        I32Const(1),
        I32Add,
        LocalTee(4),
        LocalGet(3),
        I32LtU,
        BrIf(0),
        End,
        LocalGet(1),
    ]);
    Ok(vec![PAYLOAD, EXT, ValType::I32, ValType::I32, EXT])
}

// Resolve application fonts within the current Wasm instance only. Avoid
// initializing GraphicsEnvironment when no font has been registered yet.
pub(super) fn registered<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let env = l
        .classes
        .load_builtin(Builtin::Desktop(HeadlessEnvironment));
    let cache = l
        .object_constant(ENVIRONMENT, "localGraphicsEnvironment")
        .index;
    let array = l.classes.load("[Ljava/awt/Font;")?;
    let equal = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    c.extend([
        Block(EMPTY),
        GlobalGet(cache),
        RefIsNull,
        BrIf(0),
        GlobalGet(cache),
        cast(env),
        StructGet {
            struct_type_index: env,
            field_index: 0,
        },
        LocalTee(5),
        RefIsNull,
        BrIf(0),
        Loop(EMPTY),
        LocalGet(6),
        LocalGet(5),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(5),
        cast(array),
        LocalGet(6),
        ArrayGet(array),
        LocalSet(7),
    ]);
    for method in ["getFamily", "getFontName"] {
        c.extend([
            LocalGet(7),
            Call(virtual_call(
                Builtin::Desktop(Font),
                method,
                "()Ljava/lang/String;",
                l,
            )?),
            LocalGet(1),
            Call(equal),
        ]);
    }
    c.extend([I32Or, If(EMPTY), LocalGet(0), cast(class)]);
    field(class, 3, 7, c);
    set(class, 3, c);
    c.extend([LocalGet(0), cast(class), I32Const(1)]);
    set(class, 7, c);
    c.extend([
        Br(2),
        End,
        LocalGet(6),
        I32Const(1),
        I32Add,
        LocalSet(6),
        Br(0),
        End,
        End,
    ]);
    Ok(())
}
