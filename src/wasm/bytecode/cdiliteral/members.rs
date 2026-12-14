//! Annotation equality and hashes must agree with runtime annotation proxies.
//! Scope member lookup to annotation types, including application qualifiers.
use super::super::reflection::Hint;
use super::*;

const ARRAYS: Builtin = Builtin::Streams(super::super::streams::Class::Arrays);
const TYPE_ID: u32 = 2;
const METHODS: u32 = 3;
const INDEX: u32 = 4;
const MEMBER: u32 = 5;
const NAME: u32 = 6;
const VALUE: u32 = 7;
const HASH: u32 = 8;
const OUTPUT: u32 = 9;
const TEXT_VALUE: u32 = 10;
const POSITION: u32 = 11;
const EMPTY_ARGS: u32 = 12;
fn word<R: Read + Seek>(name: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(name, l))
}
fn concat<R: Read + Seek>(n: u32, l: &mut Linker<R>) -> W<'static> {
    W::Call(l.concatenate_strings(n))
}
fn reject(c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ])
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let equals = m.name == "equals";
    let hash = m.name == "hashCode";
    let mut locals = vec![];
    if !equals {
        locals.push(PAYLOAD)
    }
    locals.extend([
        PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD, PAYLOAD, INT, PAYLOAD,
    ]);
    let annotation = l.classes.load_builtin(ANNOTATION);
    if equals {
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
            W::LocalGet(1),
        ]);
        l.type_test(annotation, c);
        reject(c)
    }
    c.extend([
        W::LocalGet(0),
        call(A, "annotationType", CLASS, l)?,
        W::LocalSet(TYPE_ID),
    ]);
    if equals {
        c.extend([
            W::LocalGet(1),
            call(ANNOTATION, "annotationType", CLASS, l)?,
            W::LocalGet(TYPE_ID),
            W::RefEq,
        ]);
        reject(c)
    } else if !hash {
        c.extend([
            word("@", l),
            W::LocalGet(TYPE_ID),
            call(Builtin::Class, "getName", TEXT, l)?,
            word("(", l),
            concat(3, l),
            W::LocalSet(OUTPUT),
        ])
    }
    let methods = l.classes.load("[Ljava/lang/reflect/Method;")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let lookup = MethodRef {
        class: Builtin::Class.name().into(),
        name: "getDeclaredMethods".into(),
        descriptor: "()[Ljava/lang/reflect/Method;".into(),
    };
    let (declared, _) = l.virtual_call_with_hints(
        class,
        &lookup,
        false,
        Some(Hint::ClassBound(annotation)),
        [None; 3],
    )?;
    let invoke = MethodRef {
        class: Builtin::Method.name().into(),
        name: "invoke".into(),
        descriptor: "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;".into(),
    };
    let invoke = l.virtual_call(class, &invoke, false)?.0;
    c.extend([
        W::LocalGet(TYPE_ID),
        W::Call(declared),
        W::LocalSet(METHODS),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::LocalSet(EMPTY_ARGS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(METHODS),
        cast(methods),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(METHODS),
        cast(methods),
        W::LocalGet(INDEX),
        W::ArrayGet(methods),
        W::LocalTee(MEMBER),
        call(Builtin::Method, "getName", TEXT, l)?,
        W::LocalSet(NAME),
        W::LocalGet(MEMBER),
        W::I32Const(1),
        call(Builtin::Method, "setAccessible", "(Z)V", l)?,
        W::LocalGet(MEMBER),
        W::LocalGet(0),
        W::LocalGet(EMPTY_ARGS),
        W::Call(invoke),
        W::LocalSet(VALUE),
    ]);
    if equals {
        c.extend([
            W::LocalGet(VALUE),
            W::LocalGet(MEMBER),
            W::LocalGet(1),
            W::LocalGet(EMPTY_ARGS),
            W::Call(invoke),
            W::Call(static_call(
                class,
                Builtin::Objects,
                "deepEquals",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                l,
            )?),
        ]);
        reject(c)
    } else if hash {
        // deepHashCode([v]) is 31 plus the member's annotation hash, including
        // primitive arrays whose identity hash would otherwise break equality.
        c.extend([
            W::LocalGet(HASH),
            W::LocalGet(NAME),
            call(Builtin::String, "hashCode", "()I", l)?,
            W::I32Const(127),
            W::I32Mul,
            W::LocalGet(VALUE),
            W::ArrayNewFixed {
                array_type_index: objects,
                array_size: 1,
            },
            W::Call(static_call(
                class,
                ARRAYS,
                "deepHashCode",
                "([Ljava/lang/Object;)I",
                l,
            )?),
            W::I32Const(31),
            W::I32Sub,
            W::I32Xor,
            W::I32Add,
            W::LocalSet(HASH),
        ]);
    } else {
        render(class, objects, l, c)?;
        c.extend([
            W::LocalGet(OUTPUT),
            W::LocalGet(INDEX),
            W::If(BlockType::Result(PAYLOAD)),
            word(", ", l),
            W::Else,
            word("", l),
            W::End,
            W::LocalGet(NAME),
            word("=", l),
            W::LocalGet(TEXT_VALUE),
            concat(5, l),
            W::LocalSet(OUTPUT),
        ])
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
    if equals {
        c.push(W::I32Const(1))
    } else if hash {
        c.push(W::LocalGet(HASH))
    } else {
        c.extend([W::LocalGet(OUTPUT), word(")", l), concat(2, l)])
    }
    Ok(locals)
}
fn render<R: Read + Seek>(
    class: u32,
    objects: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = call(Builtin::Class, "getName", TEXT, l)?;
    let string = l.runtime_string();
    let cls = l.classes.load_builtin(Builtin::Class);
    let classes = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([W::Block(BlockType::Empty), W::LocalGet(VALUE)]);
    l.type_test(string, c);
    c.extend([
        W::If(BlockType::Empty),
        word("\"", l),
        W::LocalGet(VALUE),
        word("\"", l),
        concat(3, l),
        W::LocalSet(TEXT_VALUE),
        W::Br(1),
        W::End,
        W::LocalGet(VALUE),
    ]);
    l.type_test(cls, c);
    c.extend([
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        name.clone(),
        word(".class", l),
        concat(2, l),
        W::LocalSet(TEXT_VALUE),
        W::Br(1),
        W::End,
        W::LocalGet(VALUE),
    ]);
    let strings = l.classes.load("[Ljava/lang/String;")?;
    for array in [classes, strings] {
        l.type_test(array, c);
        c.extend([
            W::If(BlockType::Empty),
            word("{", l),
            W::LocalSet(TEXT_VALUE),
            W::I32Const(0),
            W::LocalSet(POSITION),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(POSITION),
            W::LocalGet(VALUE),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(TEXT_VALUE),
            W::LocalGet(POSITION),
            W::If(BlockType::Result(PAYLOAD)),
            word(", ", l),
            W::Else,
            word("", l),
            W::End,
            W::LocalGet(VALUE),
            cast(array),
            W::LocalGet(POSITION),
            W::ArrayGet(array),
        ]);
        if array == classes {
            c.extend([name.clone(), word(".class", l), concat(4, l)]);
        } else {
            c.extend([
                W::LocalSet(TEXT_VALUE),
                word("\"", l),
                W::LocalGet(TEXT_VALUE),
                word("\"", l),
                concat(5, l),
            ]);
        }
        c.extend([
            W::LocalSet(TEXT_VALUE),
            W::LocalGet(POSITION),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(POSITION),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(TEXT_VALUE),
            word("}", l),
            concat(2, l),
            W::LocalSet(TEXT_VALUE),
            W::Br(1),
            W::End,
            W::LocalGet(VALUE),
        ]);
    }
    c.extend([
        call(Builtin::Object, "getClass", CLASS, l)?,
        call(Builtin::Class, "isArray", "()Z", l)?,
        W::If(BlockType::Empty),
        word("{", l),
        W::LocalGet(VALUE),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 1,
        },
        W::Call(static_call(
            class,
            ARRAYS,
            "deepToString",
            "([Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::LocalTee(TEXT_VALUE),
        W::I32Const(2),
        W::LocalGet(TEXT_VALUE),
        call(Builtin::String, "length", "()I", l)?,
        W::I32Const(2),
        W::I32Sub,
        call(Builtin::String, "substring", "(II)Ljava/lang/String;", l)?,
        word("}", l),
        concat(3, l),
        W::LocalSet(TEXT_VALUE),
        W::Br(1),
        W::End,
        W::LocalGet(VALUE),
        call(Builtin::Object, "toString", TEXT, l)?,
        W::LocalSet(TEXT_VALUE),
        W::End,
    ]);
    Ok(())
}
