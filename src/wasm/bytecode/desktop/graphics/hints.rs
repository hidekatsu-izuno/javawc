//! Graphics2D keeps a private snapshot. Changes never mutate the map
//! shared by a parent and child graphics context.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, collections, documents::nonnull};
use font::HINTS;

const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const ALL: &str = "(Ljava/util/Map;)V";
const CLONE: &str = "()Ljava/lang/Object;";
const READ: &str = "()Ljava/awt/RenderingHints;";
const AA: &str = "KEY_ANTIALIASING";
const TEXT: &str = "KEY_TEXT_ANTIALIASING";
const FM: &str = "KEY_FRACTIONALMETRICS";
const AA_ON: &str = "VALUE_ANTIALIAS_ON";
const TEXT_DEFAULT: &str = "VALUE_TEXT_ANTIALIAS_DEFAULT";
const TEXT_ON: &str = "VALUE_TEXT_ANTIALIAS_ON";
const FM_ON: &str = "VALUE_FRACTIONALMETRICS_ON";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Get,
    Read,
    Set,
    Replace,
    Add,
}

fn constant<R: Read + Seek>(name: &'static str, linker: &mut Linker<R>) -> W<'static> {
    W::GlobalGet(linker.object_constant(HINTS, name).index)
}

fn defaults<R: Read + Seek>(
    class: u32,
    tmp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (h, init) = collections::constructor(class, HINTS, ALL, linker)?;
    let put = virtual_call(HINTS, "put", PUT, linker)?;
    code.extend([
        W::StructNewDefault(h),
        W::LocalTee(tmp),
        W::RefNull(super::super::super::link::NULL_REF),
        W::Call(init),
    ]);
    for (key, value) in [
        (AA, "VALUE_ANTIALIAS_OFF"),
        (TEXT, TEXT_DEFAULT),
        (FM, "VALUE_FRACTIONALMETRICS_OFF"),
        ("KEY_RENDERING", "VALUE_RENDER_DEFAULT"),
        ("KEY_STROKE_CONTROL", "VALUE_STROKE_DEFAULT"),
    ] {
        code.extend([
            W::LocalGet(tmp),
            constant(key, linker),
            constant(value, linker),
            W::Call(put),
            W::Drop,
        ]);
    }
    let integer = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "valueOf",
        "(I)Ljava/lang/Integer;",
        linker,
    )?;
    code.extend([
        W::LocalGet(tmp),
        constant("KEY_TEXT_LCD_CONTRAST", linker),
        W::I32Const(140),
        W::Call(integer),
        W::Call(put),
        W::Drop,
    ]);
    Ok(())
}

fn lookup<R: Read + Seek>(
    tmp: u32,
    key: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(tmp),
        constant(key, linker),
        W::Call(virtual_call(HINTS, "get", GET, linker)?),
    ]);
    Ok(())
}

fn text<R: Read + Seek>(
    tmp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    lookup(tmp, TEXT, linker, code)?;
    code.extend([constant(TEXT_DEFAULT, linker), W::RefEq]);
    lookup(tmp, AA, linker, code)?;
    code.extend([
        constant(AA_ON, linker),
        W::RefEq,
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        constant(TEXT_ON, linker),
        W::Else,
    ]);
    lookup(tmp, TEXT, linker, code)?;
    code.push(W::End);
    Ok(())
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let tmp = match self {
            Self::Read => 1,
            Self::Set => 3,
            _ => 2,
        };
        let h = linker.classes.load_builtin(HINTS);
        code.push(W::Call(linker.initialize(h)));
        if !matches!(self, Self::Read) {
            nonnull(1, linker, code)
        }
        if matches!(self, Self::Replace) {
            defaults(class, tmp, linker, code)?;
        } else {
            get(class, HINT_MAP, code);
            code.extend([W::LocalTee(tmp), W::RefIsNull, W::If(BlockType::Empty)]);
            defaults(class, tmp, linker, code)?;
            set(class, HINT_MAP, [W::LocalGet(tmp)], code);
            code.push(W::End);
        }
        if matches!(self, Self::Get) {
            code.extend([
                W::LocalGet(tmp),
                W::LocalGet(1),
                W::Call(virtual_call(HINTS, "get", GET, linker)?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        if !matches!(self, Self::Replace) {
            code.extend([
                W::LocalGet(tmp),
                W::Call(virtual_call(HINTS, "clone", CLONE, linker)?),
            ]);
            if matches!(self, Self::Read) {
                return Ok(vec![PAYLOAD]);
            }
            code.push(W::LocalSet(tmp));
        }
        // A replacement starts from the platform defaults. OpenJDK
        // invalidates the cached FRC when applying a text-related change
        // to those defaults, not on the initial reset itself.
        let before = tmp + 1;
        if !matches!(self, Self::Replace) {
            get(class, HINT_MAP, code);
            code.push(W::LocalSet(before));
        }
        code.extend([W::LocalGet(tmp), W::LocalGet(1)]);
        if matches!(self, Self::Set) {
            code.extend([
                W::LocalGet(2),
                W::Call(virtual_call(HINTS, "put", PUT, linker)?),
                W::Drop,
            ]);
        } else {
            code.push(W::Call(virtual_call(HINTS, "putAll", ALL, linker)?));
        }
        for (key, default) in [
            (AA, "VALUE_ANTIALIAS_OFF"),
            (TEXT, TEXT_DEFAULT),
            (FM, "VALUE_FRACTIONALMETRICS_OFF"),
        ] {
            lookup(tmp, key, linker, code)?;
            if matches!(self, Self::Replace) {
                code.push(constant(default, linker))
            } else {
                lookup(before, key, linker, code)?
            }
            code.extend([W::RefEq, W::I32Eqz]);
            if key == AA {
                lookup(tmp, TEXT, linker, code)?;
                code.extend([constant(TEXT_DEFAULT, linker), W::RefEq, W::I32And]);
            } else {
                code.push(W::I32Or)
            }
        }
        code.push(W::If(BlockType::Empty));
        invalidate(class, code);
        code.push(W::End);
        set(class, HINT_MAP, [W::LocalGet(tmp)], code);
        let mut flags = vec![W::I32Const(0)];
        for (key, value, bit) in [
            (AA, AA_ON, 1),
            (TEXT, "VALUE_TEXT_ANTIALIAS_OFF", 2),
            (FM, FM_ON, 4),
            ("KEY_INTERPOLATION", "VALUE_INTERPOLATION_BILINEAR", 8),
            ("KEY_INTERPOLATION", "VALUE_INTERPOLATION_BICUBIC", 16),
        ] {
            if key == TEXT {
                text(tmp, linker, &mut flags)?;
                flags.extend([constant(TEXT_DEFAULT, linker), W::RefEq, W::I32Eqz]);
                text(tmp, linker, &mut flags)?;
                flags.extend([constant(value, linker), W::RefEq, W::I32Eqz, W::I32And]);
            } else {
                lookup(tmp, key, linker, &mut flags)?;
                flags.extend([constant(value, linker), W::RefEq]);
            }
            flags.extend([W::I32Const(bit), W::I32Mul, W::I32Or]);
        }
        lookup(tmp, "KEY_INTERPOLATION", linker, &mut flags)?;
        flags.push(W::RefIsNull);
        lookup(tmp, "KEY_RENDERING", linker, &mut flags)?;
        flags.extend([
            constant("VALUE_RENDER_QUALITY", linker),
            W::RefEq,
            W::I32And,
            W::I32Const(8),
            W::I32Mul,
            W::I32Or,
        ]);
        set(class, OPTIONS, flags, code);
        Ok(vec![PAYLOAD, PAYLOAD])
    }
}

pub(super) fn context<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    get(class, CACHED_CONTEXT, code);
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
    ]);
    let (frc, init) = collections::constructor(
        class,
        Builtin::Desktop(FontRenderContext),
        "(Ljava/awt/geom/AffineTransform;Ljava/lang/Object;Ljava/lang/Object;)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Desktop(Graphics2D),
            "getRenderingHints",
            READ,
            linker,
        )?),
        W::LocalSet(1),
        W::StructNewDefault(frc),
        W::LocalTee(2),
    ]);
    transform::copy(class, true, linker, code);
    text(1, linker, code)?;
    lookup(1, FM, linker, code)?;
    code.push(W::Call(init));
    set(class, CACHED_CONTEXT, [W::LocalGet(2)], code);
    code.push(W::LocalGet(2));
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn invalidate(class: u32, code: &mut Vec<W<'static>>) {
    set(
        class,
        CACHED_CONTEXT,
        [W::RefNull(super::super::super::link::NULL_REF)],
        code,
    );
}
