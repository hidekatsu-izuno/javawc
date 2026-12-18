use super::*;
use crate::wasm::bytecode::{boxing::Primitive, collections::Class as Collection};

pub(super) const FULL: &str = "(ZILjava/util/Locale;)Ljava/lang/String;";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    daylight_and_style: bool,
    explicit_locale: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let zone = Zone.builtin();
    let locale = Builtin::Collections(Collection::Locale);
    if !daylight_and_style || !explicit_locale {
        code.push(W::LocalGet(0));
        if daylight_and_style {
            code.extend([W::LocalGet(1), W::LocalGet(2)]);
        } else {
            code.extend([W::I32Const(0), W::I32Const(1)]);
        }
        if explicit_locale {
            code.push(W::LocalGet(1));
        } else {
            let display =
                linker.object_constant(Builtin::Collections(Collection::LocaleCategory), "DISPLAY");
            code.extend([
                W::Call(linker.initialize(display.owner)),
                W::GlobalGet(display.index),
                W::Call(static_call(
                    class,
                    locale,
                    "getDefault",
                    "(Ljava/util/Locale$Category;)Ljava/util/Locale;",
                    linker,
                )?),
            ]);
        }
        code.push(W::Call(virtual_call(zone, "getDisplayName", FULL, linker)?));
        return Ok(vec![]);
    }

    const ID_LOCAL: u32 = 4;
    const NAME: u32 = 5;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::LocalGet(2),
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::Call(word("Illegal style: ", linker)),
        W::LocalGet(2),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(NAME),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(NAME),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(zone, "getID", TEXT, linker)?),
        W::LocalSet(ID_LOCAL),
    ]);
    nonnull(3, linker, code);
    nonnull(ID_LOCAL, linker, code);
    code.extend([W::LocalGet(3), cast(linker.classes.load_builtin(locale))]);
    string_chars(ID_LOCAL, linker, code);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Shl,
        W::LocalGet(2),
        W::I32Or,
        W::Call(linker.import(Import::LegacyZoneDisplayName)),
        W::LocalTee(NAME),
        cast(chars),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    // An application-defined ID may have no localized name. Only in that
    // case consult virtual offset methods, as they can run application code.
    string_chars(ID_LOCAL, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(zone, "getRawOffset", "()I", linker)?),
        W::LocalGet(1),
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(0),
        W::Call(virtual_call(zone, "getDSTSavings", "()I", linker)?),
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Add,
        W::Call(linker.import(Import::LegacyZoneOffsetName)),
        W::RefCastNonNull(wasm_encoder::HeapType::Concrete(chars)),
        W::StructNew(string),
        W::Else,
        W::LocalGet(NAME),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 2])
}
