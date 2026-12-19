//! Module descriptor and directive text, using the descriptor's immutable
//! views so the printed order agrees with iteration on the same instance.
use super::super::{FLAGS as MODULE_FLAGS, OPEN, RAW_VERSION};
use super::*;
use crate::wasm::bytecode::exceptions::PAYLOAD;

const EMPTY: BlockType = BlockType::Empty;
const TEXT: &str = "()Ljava/lang/String;";
const SET: &str = "()Ljava/util/Set;";
const RESULT: u32 = 1;
const ITEMS: u32 = 2;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    short: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Some(Builtin::Language(owner)) = l.classes.builtin(class) else {
        unreachable!()
    };
    let ty = Builtin::Language(owner);
    let concat2 = l.concatenate_strings(2);
    let concat3 = l.concatenate_strings(3);
    match owner {
        Class::ModuleDescriptor if short => {
            name_version(class, ty, false, l, c)?;
        }
        Class::ModuleDescriptor => {
            field(class, MODULE_FLAGS, 0, c);
            c.extend([
                W::I32Const(OPEN),
                W::I32And,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(concat::word("open module { name: ", l)),
                W::Else,
                W::Call(concat::word("module { name: ", l)),
                W::End,
                W::LocalGet(0),
                W::Call(virtual_call(ty, "toNameAndVersion", TEXT, l)?),
                W::Call(concat2),
                W::LocalSet(RESULT),
            ]);
            for (name, prefix) in [
                ("requires", ", "),
                ("uses", ", uses: "),
                ("exports", ", exports: "),
                ("opens", ", opens: "),
                ("provides", ", provides: "),
            ] {
                append_collection(ty, name, SET, prefix, l, c)?;
            }
            c.extend([
                W::LocalGet(RESULT),
                W::Call(concat::word(" }", l)),
                W::Call(concat2),
            ]);
        }
        Class::ModuleDirective(Provides) => {
            field(class, NAME, 0, c);
            c.extend([
                W::Call(concat::word(" with ", l)),
                W::LocalGet(0),
                W::Call(virtual_call(ty, "providers", "()Ljava/util/List;", l)?),
                W::Call(l.object_to_string()?),
                W::Call(concat3),
            ]);
        }
        Class::ModuleDirective(kind) => {
            let mods = match kind {
                Requires => ModifierClass::Requires,
                Exports => ModifierClass::Exports,
                Opens => ModifierClass::Opens,
                Provides => unreachable!(),
            };
            c.extend([W::Call(concat::word("", l)), W::LocalSet(RESULT)]);
            for (name, bit) in mods.names().iter().zip(mods.masks()) {
                field(class, FLAGS, 0, c);
                c.extend([
                    W::I32Const(i32::from(*bit)),
                    W::I32And,
                    W::If(EMPTY),
                    W::LocalGet(RESULT),
                    W::Call(concat::word(&format!("{} ", name.to_ascii_lowercase()), l)),
                    W::Call(concat2),
                    W::LocalSet(RESULT),
                    W::End,
                ]);
            }
            c.push(W::LocalGet(RESULT));
            if kind == Requires {
                name_version(class, ty, true, l, c)?;
                c.push(W::Call(concat2));
            } else {
                field(class, NAME, 0, c);
                c.extend([W::Call(concat2), W::LocalSet(RESULT)]);
                append_collection(ty, "targets", SET, " to ", l, c)?;
                c.push(W::LocalGet(RESULT));
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![PAYLOAD; 2])
}

// Unparseable raw versions are not shown in either representation.
fn name_version<R: Read + Seek>(
    class: u32,
    ty: Builtin,
    requires: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (getter, slot, separator) = if requires {
        ("compiledVersion", VERSION, " (@")
    } else {
        ("version", RAW_VERSION, "@")
    };
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(ty, getter, "()Ljava/util/Optional;", l)?),
        W::Call(virtual_call(
            Builtin::Http(http::Class::Optional),
            "isPresent",
            "()Z",
            l,
        )?),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, NAME, 0, c);
    c.push(W::Call(concat::word(separator, l)));
    field(class, slot, 0, c);
    if requires {
        c.push(W::Call(concat::word(")", l)));
    }
    c.extend([
        W::Call(l.concatenate_strings(if requires { 4 } else { 3 })),
        W::Else,
    ]);
    field(class, NAME, 0, c);
    c.push(W::End);
    Ok(())
}

fn append_collection<R: Read + Seek>(
    ty: Builtin,
    getter: &str,
    descriptor: &str,
    prefix: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(ty, getter, descriptor, l)?),
        W::LocalTee(ITEMS),
        W::Call(virtual_call(
            Builtin::Collections(collections::Class::Collection),
            "isEmpty",
            "()Z",
            l,
        )?),
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(RESULT),
        W::Call(concat::word(prefix, l)),
        W::LocalGet(ITEMS),
        W::Call(l.object_to_string()?),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(RESULT),
        W::End,
    ]);
    Ok(())
}
