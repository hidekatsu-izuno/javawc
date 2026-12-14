//! Roots are shared within one application, not stored on the host filesystem.
use super::*;

fn finish_node<R: Read + Seek>(
    class: u32,
    tmp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::I32Const(0));
    for owner in [MAP, MAP, LIST, LIST] {
        let ty = linker.builtin_instance(owner);
        let ctor = linker
            .construct(class, &reference(owner, "()V"), ty, ty)?
            .expect("preferences collection constructor");
        code.extend([
            W::StructNewDefault(ty),
            W::LocalTee(tmp),
            W::Call(ctor),
            W::LocalGet(tmp),
        ]);
    }
    code.push(W::StructNew(linker.builtin_instance(MEMORY)));
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match method {
        Method::Root(user) => {
            let root = linker.builtin_global(
                if user {
                    "preferences.user"
                } else {
                    "preferences.system"
                },
                Value::Ref(OBJECT),
            );
            code.extend([
                W::GlobalGet(root),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(word("", linker)),
                W::Call(word("/", linker)),
                W::RefNull(NULL_REF),
                W::I32Const(user as i32),
            ]);
            finish_node(class, 0, linker, code)?;
            code.extend([W::GlobalSet(root), W::End, W::GlobalGet(root)]);
            return Ok(vec![PAYLOAD]);
        }
        Method::Package(user) => {
            nonnull(0, linker, code);
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(Builtin::Class, "isArray", "()Z", linker)?),
            ]);
            reject_if(Builtin::IllegalArgumentException, linker, code);
            code.extend([
                W::Call(static_call(
                    class,
                    PREFS,
                    if user { "userRoot" } else { "systemRoot" },
                    ROOT,
                    linker,
                )?),
                W::LocalGet(0),
                W::Call(virtual_call(Builtin::Class, "getName", STR, linker)?),
                W::LocalTee(1),
                W::I32Const(46),
                W::Call(virtual_call(
                    Builtin::String,
                    "lastIndexOf",
                    "(I)I",
                    linker,
                )?),
                W::LocalTee(2),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word("<unnamed>", linker)),
                W::Else,
                W::LocalGet(1),
                W::I32Const(0),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::String,
                    "substring",
                    "(II)Ljava/lang/String;",
                    linker,
                )?),
                W::I32Const(46),
                W::I32Const(47),
                W::Call(virtual_call(
                    Builtin::String,
                    "replace",
                    "(CC)Ljava/lang/String;",
                    linker,
                )?),
                W::End,
                W::Call(virtual_call(PREFS, "node", NODE, linker)?),
            ]);
            return Ok(vec![PAYLOAD, ValType::I32]);
        }
        Method::Field(f) => {
            if f == PARENT {
                check_live(class, linker, code);
            }
            field(class, f, 0, code);
        }
        Method::Text => {
            field(class, USER, 0, code);
            code.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word("User Preference Node: ", linker)),
                W::Else,
                W::Call(word("System Preference Node: ", linker)),
                W::End,
            ]);
            field(class, PATH, 0, code);
            code.push(W::Call(linker.concatenate_strings(2)));
        }
        Method::Node(create) => return walk(create, class, linker, code),
        Method::Keys(which) => {
            check_live(class, linker, code);
            let array = linker.classes.load("[Ljava/lang/String;")?;
            field(class, which, 0, code);
            code.extend([
                W::LocalTee(1),
                W::Call(virtual_call(MAP, "size", "()I", linker)?),
                W::ArrayNewDefault(array),
                W::LocalSet(2),
                W::LocalGet(1),
                W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", linker)?),
                W::Call(virtual_call(
                    Builtin::Collections(Collection::Set),
                    "iterator",
                    "()Ljava/util/Iterator;",
                    linker,
                )?),
                W::LocalSet(1),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                cast(array),
                W::ArrayLen,
                W::LocalGet(3),
                W::I32Eq,
                W::BrIf(1),
                W::LocalGet(2),
                cast(array),
                W::LocalGet(3),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Collections(Collection::Iterator),
                    "next",
                    "()Ljava/lang/Object;",
                    linker,
                )?),
                W::ArraySet(array),
                W::LocalGet(3),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(3),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(2),
            ]);
            return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
        }
        Method::RemoveNode => {
            field(class, PARENT, 0, code);
            code.extend([W::LocalTee(1), W::RefIsNull]);
            reject_if(Builtin::UnsupportedOperationException, linker, code);
            check_live(class, linker, code);
            // Each recursive removal detaches itself from this map.
            field(class, CHILDREN, 0, code);
            code.extend([
                W::LocalSet(2),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                W::Call(virtual_call(MAP, "size", "()I", linker)?),
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(2),
                W::LocalGet(2),
                W::Call(virtual_call(
                    MAP,
                    "firstKey",
                    "()Ljava/lang/Object;",
                    linker,
                )?),
                W::Call(virtual_call(MAP, "get", QUERY, linker)?),
                W::Call(virtual_call(PREFS, "removeNode", "()V", linker)?),
                W::Br(0),
                W::End,
                W::End,
            ]);
            field(class, CHILDREN, 1, code);
            field(class, NAME, 0, code);
            code.extend([
                W::Call(virtual_call(MAP, "remove", QUERY, linker)?),
                W::Drop,
                W::LocalGet(0),
                cast(class),
                W::I32Const(1),
                W::StructSet {
                    struct_type_index: class,
                    field_index: REMOVED,
                },
            ]);
            events::notify(true, 1, 0, None, linker, code)?;
            return Ok(vec![PAYLOAD; 2]);
        }
        Method::Sync => check_live(class, linker, code),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn walk<R: Read + Seek>(
    create: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const AT: u32 = 2;
    const SEG: u32 = 3;
    const CHILD: u32 = 4;
    const TEMP: u32 = 5;
    const START: u32 = 6;
    const END: u32 = 7;
    const LEN: u32 = 8;
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::LocalSet(LEN),
    ]);
    if !create {
        code.extend([W::LocalGet(LEN), W::I32Eqz, W::If(BlockType::Empty)]);
        field(class, REMOVED, 0, code);
        code.extend([W::I32Eqz, W::Return, W::End]);
    }
    check_live(class, linker, code);
    code.extend([
        W::LocalGet(0),
        W::LocalSet(AT),
        W::Block(BlockType::Empty),
        W::LocalGet(LEN),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::Call(virtual_call(Builtin::String, "charAt", "(I)C", linker)?),
        W::I32Const(47),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, USER, 0, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(static_call(class, PREFS, "userRoot", ROOT, linker)?),
        W::Else,
        W::Call(static_call(class, PREFS, "systemRoot", ROOT, linker)?),
        W::End,
        W::LocalSet(AT),
        W::I32Const(1),
        W::LocalTee(START),
        W::LocalGet(LEN),
        W::I32Eq,
        W::BrIf(1),
        W::End,
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::I32Const(47),
        W::LocalGet(START),
        W::Call(virtual_call(Builtin::String, "indexOf", "(II)I", linker)?),
        W::LocalTee(END),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(LEN),
        W::LocalSet(END),
        W::End,
        W::LocalGet(START),
        W::LocalGet(END),
        W::I32Eq,
    ]);
    reject_if(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(START),
        W::LocalGet(END),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(SEG),
    ]);
    field(class, CHILDREN, AT, code);
    code.extend([
        W::LocalGet(SEG),
        W::Call(virtual_call(MAP, "get", QUERY, linker)?),
        W::LocalTee(CHILD),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if create {
        code.extend([
            W::LocalGet(END),
            W::LocalGet(START),
            W::I32Sub,
            W::I32Const(80),
            W::I32GtU,
        ]);
        reject_if(Builtin::IllegalArgumentException, linker, code);
        code.push(W::LocalGet(SEG));
        field(class, PATH, AT, code);
        field(class, PARENT, AT, code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(word("", linker)),
            W::Else,
            W::Call(word("/", linker)),
            W::End,
            W::LocalGet(SEG),
            W::Call(linker.concatenate_strings(3)),
            W::LocalGet(AT),
        ]);
        field(class, USER, AT, code);
        finish_node(class, TEMP, linker, code)?;
        code.push(W::LocalSet(CHILD));
        field(class, CHILDREN, AT, code);
        code.extend([
            W::LocalGet(SEG),
            W::LocalGet(CHILD),
            W::Call(virtual_call(MAP, "put", INSERT, linker)?),
            W::Drop,
        ]);
        events::notify(true, AT, CHILD, Some(CHILD), linker, code)?;
    } else {
        code.extend([W::I32Const(0), W::Return]);
    }
    code.extend([
        W::End,
        W::LocalGet(CHILD),
        W::LocalSet(AT),
        W::LocalGet(END),
        W::LocalGet(LEN),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(END),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(START),
        W::Br(0),
        W::End,
        W::End,
        if create {
            W::LocalGet(AT)
        } else {
            W::I32Const(1)
        },
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}
