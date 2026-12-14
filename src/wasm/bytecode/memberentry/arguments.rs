//! Split nested class names only at the top level, ignoring angle-bracket
//! sections inside the owner or in a generic argument.
use super::*;
const INDICATOR: Builtin = Builtin::Opcodes(super::super::opcodes::Class::WildcardIndicator);
fn indicator<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let ty = l.builtin_instance(INDICATOR);
    c.extend([
        W::Call(l.initialize(ty)),
        W::GlobalGet(l.object_constant(INDICATOR, name).index),
    ])
}
fn add(index: u32, n: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(index),
        W::I32Const(n),
        W::I32Add,
        W::LocalSet(index),
    ])
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name {
        "wildcardIndicator" | "boundType" => {
            field(class, u32::from(m.name == "boundType"), 0, c);
            return Ok(vec![]);
        }
        "unbounded" => {
            c.push(W::StructNew(StarArg.ty(l)));
            return Ok(vec![]);
        }
        "bounded" | "of" | "extendsOf" | "superOf" => {
            nonnull(0, l, c);
            if m.name == "bounded" {
                nonnull(1, l, c);
                c.extend([W::LocalGet(0), W::LocalGet(1)])
            } else {
                indicator(
                    match m.name {
                        "extendsOf" => "EXTENDS",
                        "superOf" => "SUPER",
                        _ => "NONE",
                    },
                    l,
                    c,
                );
                c.push(W::LocalGet(0))
            }
            c.push(W::StructNew(BoundArg.ty(l)));
            return Ok(vec![]);
        }
        _ => {}
    }
    let optional = contract("java/util/Optional");
    let ty = Builtin::MemberEntry(ClassTypeSig);
    if m.name == "classDesc" {
        c.extend([
            W::LocalGet(0),
            call(ty, "outerType", "()Ljava/util/Optional;", l)?,
            W::LocalTee(1),
            call(optional, "isPresent", "()Z", l)?,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(1),
            call(optional, "get", "()Ljava/lang/Object;", l)?,
            call(ty, "classDesc", "()Ljava/lang/constant/ClassDesc;", l)?,
            W::LocalGet(0),
            call(ty, "className", TEXT, l)?,
            call(
                CLASS,
                "nested",
                "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                l,
            )?,
            W::Else,
            W::LocalGet(0),
            call(ty, "className", TEXT, l)?,
            W::Call(static_call(
                class,
                CLASS,
                "ofInternalName",
                "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                l,
            )?),
            W::End,
        ]);
        return Ok(vec![PAYLOAD]);
    }
    let char_at = call(STRING, "charAt", "(I)C", l)?;
    let sub = call(STRING, "substring", "(II)Ljava/lang/String;", l)?;
    // 1 text, 2 name start, 3 name end, 4 cursor, 5 depth, 6 char, 7 final ';'
    field(class, 0, 0, c);
    c.extend([
        W::LocalTee(1),
        call(STRING, "length", "()I", l)?,
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(7),
        W::LocalSet(3),
        W::I32Const(1),
        W::LocalTee(2),
        W::LocalSet(4),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(7),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(4),
        char_at.clone(),
        W::LocalSet(6),
        W::LocalGet(5),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(6),
        W::I32Const(46),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
        W::LocalGet(7),
        W::LocalSet(3),
        W::End,
        W::LocalGet(6),
        W::I32Const(60),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalSet(3),
        W::End,
        W::End,
    ]);
    depth(c);
    add(4, 1, c);
    c.extend([W::Br(0), W::End, W::End]);
    let mut locals = vec![PAYLOAD, INT, INT, INT, INT, INT, INT];
    match m.name {
        "className" => c.extend([W::LocalGet(1), W::LocalGet(2), W::LocalGet(3), sub]),
        "outerType" => c.extend([
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(static_call(
                class,
                optional,
                "empty",
                "()Ljava/util/Optional;",
                l,
            )?),
            W::Else,
            W::LocalGet(1),
            W::I32Const(0),
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Sub,
            sub,
            W::Call(concat::word(";", l)),
            W::Call(l.concatenate_strings(2)),
            signatures::parse(class, l)?,
            W::Call(static_call(
                class,
                optional,
                "of",
                "(Ljava/lang/Object;)Ljava/util/Optional;",
                l,
            )?),
            W::End,
        ]),
        "typeArgs" => {
            locals.extend([PAYLOAD, INT, PAYLOAD]);
            let array = contract("java/util/ArrayList");
            let t = l.builtin_instance(array);
            let ctor = crate::java::classfile::MethodRef {
                class: array.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            };
            let init = l.construct(t, &ctor, t, t)?.expect("ArrayList()");
            let append = call(array, "add", "(Ljava/lang/Object;)Z", l)?;
            c.extend([
                W::StructNewDefault(t),
                W::LocalTee(8),
                W::Call(init),
                W::LocalGet(3),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(4),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(4),
                W::LocalGet(7),
                W::I32Const(1),
                W::I32Sub,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(1),
                W::LocalGet(4),
                char_at.clone(),
                W::LocalTee(6),
                W::I32Const(42),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(8),
                W::StructNew(StarArg.ty(l)),
                append.clone(),
                W::Drop,
            ]);
            add(4, 1, c);
            c.extend([W::Br(1), W::End]);
            indicator("NONE", l, c);
            c.push(W::LocalSet(10));
            for (ch, text) in [(43, "EXTENDS"), (45, "SUPER")] {
                c.extend([
                    W::LocalGet(6),
                    W::I32Const(ch),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                indicator(text, l, c);
                c.push(W::LocalSet(10));
                add(4, 1, c);
                c.push(W::End);
            }
            c.extend([
                W::LocalGet(4),
                W::LocalSet(9),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(4),
                W::LocalGet(7),
                W::I32GeU,
                W::If(BlockType::Empty),
            ]);
            throw(BAD, l, c);
            c.extend([
                W::End,
                W::LocalGet(1),
                W::LocalGet(4),
                char_at,
                W::LocalSet(6),
            ]);
            add(4, 1, c);
            depth(c);
            c.extend([
                W::LocalGet(5),
                W::BrIf(0),
                W::LocalGet(6),
                W::I32Const(59),
                W::I32Eq,
                W::BrIf(1),
                W::Call(concat::word("BCDFIJSZ", l)),
                W::LocalGet(6),
                call(STRING, "indexOf", "(I)I", l)?,
                W::I32Const(0),
                W::I32GeS,
                W::LocalGet(4),
                W::I32Const(1),
                W::I32Sub,
                W::LocalGet(9),
                W::I32GtU,
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::LocalGet(4),
                W::I32Const(2),
                W::I32Sub,
                call(STRING, "charAt", "(I)C", l)?,
                W::I32Const(91),
                W::I32Eq,
                W::BrIf(2),
                W::End,
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(8),
                W::LocalGet(10),
                W::LocalGet(1),
                W::LocalGet(9),
                W::LocalGet(4),
                sub,
                signatures::parse(class, l)?,
                W::StructNew(BoundArg.ty(l)),
                append,
                W::Drop,
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(8),
                W::Call(static_call(
                    class,
                    contract("java/util/Collections"),
                    "unmodifiableList",
                    "(Ljava/util/List;)Ljava/util/List;",
                    l,
                )?),
            ]);
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
fn depth(c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(5),
        W::LocalGet(6),
        W::I32Const(60),
        W::I32Eq,
        W::I32Add,
        W::LocalGet(6),
        W::I32Const(62),
        W::I32Eq,
        W::I32Sub,
        W::LocalSet(5),
    ])
}

// Build the class-file spelling. An inner class follows the outer signature
// with a dot in place of its final semicolon.
pub(super) fn factory<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let outer = m
        .desc
        .starts_with("(Ljava/lang/classfile/Signature$ClassTypeSig;");
    let name = u32::from(outer);
    let args = name + 1;
    let text = args + 1;
    let index = text + 1;
    let arg = text + 2;
    let a = l.classes.load("[Ljava/lang/classfile/Signature$TypeArg;")?;
    let sig = call(Builtin::MemberEntry(Signature), "signatureString", TEXT, l)?;
    let len = call(STRING, "length", "()I", l)?;
    let sub = call(STRING, "substring", "(II)Ljava/lang/String;", l)?;
    nonnull(name, l, c);
    nonnull(args, l, c);
    if outer {
        c.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(0),
            sig.clone(),
            W::LocalTee(text),
            W::I32Const(0),
            W::LocalGet(text),
            len.clone(),
            W::I32Const(1),
            W::I32Sub,
            sub.clone(),
            W::Call(concat::word(".", l)),
            W::Call(l.concatenate_strings(2)),
            W::Else,
        ])
    }
    c.push(W::Call(concat::word("L", l)));
    if outer {
        c.push(W::End)
    }
    c.push(W::LocalGet(name));
    if m.desc.contains("ClassDesc;") {
        c.extend([
            call(CLASS, "isClassOrInterface", "()Z", l)?,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(BAD, l, c);
        c.extend([
            W::End,
            W::LocalGet(name),
            call(CLASS, "descriptorString", TEXT, l)?,
            W::LocalTee(text),
            W::I32Const(1),
            W::LocalGet(text),
            len,
            W::I32Const(1),
            W::I32Sub,
            sub,
        ]);
    } else {
        c.extend([
            W::I32Const(46),
            W::I32Const(47),
            call(STRING, "replace", "(CC)Ljava/lang/String;", l)?,
        ])
    }
    c.extend([
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(text),
        W::LocalGet(args),
        super::super::documents::cast(a),
        W::ArrayLen,
        W::If(BlockType::Empty),
        W::LocalGet(text),
        W::Call(concat::word("<", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(text),
        W::Loop(BlockType::Empty),
        W::LocalGet(args),
        super::super::documents::cast(a),
        W::LocalGet(index),
        W::ArrayGet(a),
        W::LocalSet(arg),
    ]);
    nonnull(arg, l, c);
    c.extend([W::LocalGet(text), W::LocalGet(arg)]);
    let unbounded = l.classes.load_builtin(Builtin::MemberEntry(Unbounded));
    l.type_test(unbounded, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("*", l)),
        W::Else,
    ]);
    let bounded = Builtin::MemberEntry(Bounded);
    for (wildcard, prefix) in [("EXTENDS", "+"), ("SUPER", "-")] {
        c.extend([
            W::LocalGet(arg),
            call(
                bounded,
                "wildcardIndicator",
                "()Ljava/lang/classfile/Signature$TypeArg$Bounded$WildcardIndicator;",
                l,
            )?,
        ]);
        indicator(wildcard, l, c);
        c.extend([
            W::RefEq,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word(prefix, l)),
            W::Else,
        ])
    }
    c.extend([
        W::Call(concat::word("", l)),
        W::End,
        W::End,
        W::LocalGet(arg),
        call(
            bounded,
            "boundType",
            "()Ljava/lang/classfile/Signature$RefTypeSig;",
            l,
        )?,
        sig,
        W::Call(l.concatenate_strings(2)),
        W::End,
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(text),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(args),
        super::super::documents::cast(a),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
        W::LocalGet(text),
        W::Call(concat::word(">", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(text),
        W::End,
        W::LocalGet(text),
        W::Call(concat::word(";", l)),
        W::Call(l.concatenate_strings(2)),
        signatures::parse(class, l)?,
    ]);
    Ok(vec![PAYLOAD, INT, PAYLOAD])
}
