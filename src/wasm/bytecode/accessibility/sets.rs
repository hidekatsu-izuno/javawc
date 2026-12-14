use super::*;

fn relation<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load(TARGETS)?;
    match m.name {
        "getKey" => field(class, 0, 0, c),
        "getTarget" => {
            field(class, 1, 0, c);
            c.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::ArrayNewDefault(a),
                W::Return,
                W::End,
            ]);
            crypto::clone_array(a, 1, 2, 3, false, c);
            c.push(W::LocalGet(2));
            return Ok(vec![PAYLOAD, PAYLOAD, INT]);
        }
        "<init>" | "setTarget" => {
            let ctor = m.name == "<init>";
            if ctor {
                set(class, 0, 1, c)
            }
            if m.desc.contains("Object;") {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(if ctor { 2 } else { 1 }),
                ]);
                if !m.desc.contains('[') {
                    c.push(W::ArrayNewFixed {
                        array_type_index: a,
                        array_size: 1,
                    })
                }
                c.push(store(class, 1))
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
const GET: &str = "(Ljava/lang/String;)Ljavax/accessibility/AccessibleRelation;";
const RELSET: Builtin = Builtin::Accessibility(AccessibleRelationSet);
const ONE: &str = "(Ljava/lang/Object;)Z";

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if m.owner == AccessibleRelation {
        return relation(m, class, l, c);
    }
    let relations = m.owner == AccessibleRelationSet;
    let vector = contract("java/util/Vector");
    let a = l.classes.load(if relations {
        "[Ljavax/accessibility/AccessibleRelation;"
    } else {
        "[Ljavax/accessibility/AccessibleState;"
    })?;
    let size = call(vector, "size", "()I", l)?;
    let elem = call(vector, "get", "(I)Ljava/lang/Object;", l)?;
    if m.name == "<init>" {
        let (ty, ctor) = init(vector, "()V", l)?;
        let slot = if m.desc == "()V" { 1 } else { 2 };
        c.extend([W::StructNewDefault(ty), W::LocalTee(slot), W::Call(ctor)]);
        set(class, 0, slot, c);
        if slot == 2 {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                call(Builtin::Accessibility(m.owner), "addAll", m.desc, l)?,
            ])
        }
        return Ok(vec![PAYLOAD]);
    }
    match m.name {
        "addAll" => {
            nonnull(1, l, c);
            let add = if relations {
                "(Ljavax/accessibility/AccessibleRelation;)Z"
            } else {
                "(Ljavax/accessibility/AccessibleState;)Z"
            };
            c.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                W::LocalGet(1),
                cast(a),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(0),
                W::LocalGet(1),
                cast(a),
                W::LocalGet(2),
                W::ArrayGet(a),
                call(Builtin::Accessibility(m.owner), "add", add, l)?,
                W::Drop,
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(2),
                W::Br(0),
                W::End,
                W::End,
            ]);
            return Ok(vec![INT]);
        }
        "contains" if relations => c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            call(RELSET, "get", GET, l)?,
            W::RefIsNull,
            W::I32Eqz,
        ]),
        "get" => {
            field(class, 0, 0, c);
            c.extend([
                W::LocalSet(2),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(3),
                W::LocalGet(2),
                size,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(2),
                W::LocalGet(3),
                elem,
                W::LocalTee(4),
                call(REL, "getKey", TEXT, l)?,
                W::LocalGet(1),
                call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?,
                W::If(BlockType::Empty),
                W::LocalGet(4),
                W::Return,
                W::End,
                W::LocalGet(3),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(3),
                W::Br(0),
                W::End,
                W::End,
                NIL,
            ]);
            return Ok(vec![PAYLOAD, INT, PAYLOAD]);
        }
        "size" | "clear" => {
            field(class, 0, 0, c);
            c.push(call(vector, m.name, m.desc, l)?)
        }
        "remove" | "contains" => {
            field(class, 0, 0, c);
            c.extend([W::LocalGet(1), call(vector, m.name, ONE, l)?])
        }
        "add" => {
            if relations {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    call(REL, "getKey", TEXT, l)?,
                    call(RELSET, "get", GET, l)?,
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                let arr = l.classes.load(TARGETS)?;
                let get = call(REL, "getTarget", "()[Ljava/lang/Object;", l)?;
                let copy = W::ArrayCopy {
                    array_type_index_src: arr,
                    array_type_index_dst: arr,
                };
                c.extend([
                    W::LocalGet(2),
                    get.clone(),
                    W::LocalTee(3),
                    cast(arr),
                    W::ArrayLen,
                    W::LocalTee(6),
                    W::LocalGet(1),
                    get,
                    W::LocalTee(4),
                    cast(arr),
                    W::ArrayLen,
                    W::LocalTee(7),
                    W::I32Add,
                    W::ArrayNewDefault(arr),
                    W::LocalTee(5),
                    cast(arr),
                    W::I32Const(0),
                    W::LocalGet(3),
                    cast(arr),
                    W::I32Const(0),
                    W::LocalGet(6),
                    copy.clone(),
                    W::LocalGet(5),
                    cast(arr),
                    W::LocalGet(6),
                    W::LocalGet(4),
                    cast(arr),
                    W::I32Const(0),
                    W::LocalGet(7),
                    copy,
                    W::LocalGet(2),
                    W::LocalGet(5),
                    call(REL, "setTarget", "([Ljava/lang/Object;)V", l)?,
                    W::I32Const(1),
                    W::Return,
                    W::End,
                ])
            } else {
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    call(vector, "contains", ONE, l)?,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ])
            }
            field(class, 0, 0, c);
            c.extend([W::LocalGet(1), call(vector, "add", ONE, l)?]);
            if relations {
                return Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, INT, INT]);
            }
        }
        "toArray" | "toString" => {
            let array = m.name == "toArray";
            field(class, 0, 0, c);
            c.extend([W::LocalTee(1), size, W::LocalSet(2)]);
            if array {
                c.extend([W::LocalGet(2), W::ArrayNewDefault(a)])
            } else if relations {
                c.push(W::Call(concat::word("", l)))
            } else {
                c.push(NIL)
            }
            c.extend([
                W::LocalSet(4),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(3),
                W::LocalGet(2),
                W::I32GeU,
                W::BrIf(1),
            ]);
            if array {
                c.extend([W::LocalGet(4), cast(a), W::LocalGet(3)])
            } else {
                c.extend([
                    W::LocalGet(3),
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::Call(concat::word(",", l)),
                    W::Call(l.concatenate_strings(2)),
                    W::LocalSet(4),
                    W::End,
                ])
            }
            c.extend([W::LocalGet(1), W::LocalGet(3), elem]);
            if array {
                c.push(W::ArraySet(a))
            } else {
                c.extend([
                    call(BUNDLE, "toDisplayString", TEXT, l)?,
                    W::LocalSet(5),
                    W::LocalGet(3),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(4),
                    W::LocalGet(5),
                    W::Call(l.concatenate_strings(2)),
                    W::Else,
                    W::LocalGet(5),
                    W::End,
                    W::LocalSet(4),
                ])
            }
            c.extend([
                W::LocalGet(3),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(3),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(4),
            ]);
            return Ok(vec![PAYLOAD, INT, INT, PAYLOAD, PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
