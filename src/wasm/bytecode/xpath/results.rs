//! Java 9+ typed XPath results and node iteration.
use super::super::enums;
use super::*;
const TYPES: Builtin = Builtin::Xpath(ResultType);
const LIST: Builtin = Builtin::Document(D::NodeList);
pub(in crate::wasm::bytecode) const NAMES: &[&str] =
    &["ANY", "BOOLEAN", "NUMBER", "STRING", "NODESET", "NODE"];

pub(super) fn mode<R: Read + Seek>(
    arg: u32,
    slot: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    nonnull(arg, l, c);
    c.push(W::Block(BlockType::Empty));
    for (kind, i) in [
        (Builtin::String, 0),
        (Builtin::Wrapper(Primitive::Double), 1),
        (Builtin::Wrapper(Primitive::Boolean), 2),
        (Builtin::Xpath(Nodes), 3),
        (Builtin::Document(D::Node), 4),
        (Builtin::Xpath(Evaluation), 5),
        (Builtin::Wrapper(Primitive::Int), 6),
        (Builtin::Wrapper(Primitive::Long), 7),
        (Builtin::Number, 1),
    ] {
        if kind == Builtin::Number && slot.is_some() {
            continue;
        }
        let ty = l.classes.load_builtin(kind);
        c.extend([
            W::LocalGet(arg),
            W::Call(l.class_mirror(ty).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        if let Some(local) = slot {
            c.extend([W::I32Const(i), W::LocalSet(local), W::Br(1)])
        } else {
            xml_constants::emit(
                Builtin::Xpath(Constants),
                match i {
                    5 => "any",
                    6 | 7 => "NUMBER",
                    _ => xml_constants::XPATH[i as usize],
                },
                l,
                c,
            );
            c.push(W::Return)
        }
        c.push(W::End);
    }
    if slot.is_some() {
        throw(Builtin::IllegalArgumentException, l, c)
    }
    c.push(W::End);
    if slot.is_none() {
        c.push(NIL)
    }
}

// Stack contains the Java value. Only untyped evaluation returns a result object.
pub(super) fn finish<R: Read + Seek>(
    slot: u32,
    original: u32,
    kind: &'static str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let class = l.classes.load_builtin(TYPES);
    c.extend([
        W::LocalSet(slot),
        W::LocalGet(original),
        W::I32Const(5),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Call(l.initialize(class)),
        W::GlobalGet(l.object_constant(TYPES, kind).index),
        W::LocalGet(slot),
        W::StructNew(l.builtin_instance(Builtin::Xpath(EvaluationImpl))),
        W::Return,
        W::End,
        W::LocalGet(slot),
    ]);
}
pub(super) fn emit<R: Read + Seek>(
    owner: Class,
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    match name {
        "values" => enums::values(TYPES, l, c)?,
        "valueOf" => enums::value_of(TYPES, l, c),
        "getQNameType" => mode(0, None, l, c),
        "type" | "value" => field(class, u32::from(name == "value"), 0, c),
        "iterator" => {
            field(class, 0, 0, c);
            c.extend([
                W::I32Const(0),
                W::StructNew(l.builtin_instance(Builtin::Xpath(Cursor))),
            ])
        }
        "size" => {
            field(class, 0, 0, c);
            c.push(W::Call(virtual_call(LIST, "getLength", "()I", l)?))
        }
        "hasNext" | "get" | "next" => {
            let index = |c: &mut Vec<W<'static>>| {
                if owner == Cursor {
                    field(class, 1, 0, c)
                } else {
                    c.push(W::LocalGet(1))
                }
            };
            index(c);
            field(class, 0, 0, c);
            c.extend([
                W::Call(virtual_call(LIST, "getLength", "()I", l)?),
                W::I32LtU,
            ]);
            if name != "hasNext" {
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(
                    if name == "get" {
                        Builtin::IndexOutOfBoundsException
                    } else {
                        Builtin::NoSuchElementException
                    },
                    l,
                    c,
                );
                c.push(W::End);
                field(class, 0, 0, c);
                index(c);
                c.push(W::Call(virtual_call(
                    LIST,
                    "item",
                    "(I)Lorg/w3c/dom/Node;",
                    l,
                )?));
                if owner == Cursor {
                    c.extend([W::LocalGet(0), cast(class)]);
                    index(c);
                    c.extend([W::I32Const(1), W::I32Add, set(class, 1)])
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}
