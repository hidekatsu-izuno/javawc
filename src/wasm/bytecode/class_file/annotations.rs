//! Class-file annotations retain their model and an index into its annotation tree.
use super::super::boxing::Primitive;
use super::*;

macro_rules! kinds {
    ($($kind:ident=$tag:literal),+) => {
        #[derive(Clone,Copy,Eq,PartialEq)]
        pub(crate) enum A { $($kind),+ }
        impl A {
            pub(super) const ALL:&[Self]=&[$(Self::$kind),+];
            pub(super) fn name(self)->&'static str{
                match self {$(Self::$kind=>concat!("java/lang/classfile/AnnotationValue$Of",stringify!($kind)),)+}
            }
            pub(super) fn implementation(self)->&'static str{
                match self {$(Self::$kind=>concat!("javawc/internal/Annotation",stringify!($kind)),)+}
            }
            pub(super) fn tag(self)->u8{
                match self {$(Self::$kind=>$tag,)+}
            }
        }
    }
}
kinds!(
    Int = b'I',
    Byte = b'B',
    Char = b'C',
    Short = b'S',
    Boolean = b'Z',
    Long = b'J',
    Float = b'F',
    Double = b'D',
    String = b's',
    Class = b'c',
    Enum = b'e',
    Array = b'[',
    Annotation = b'@'
);

#[derive(Clone, Copy)]
pub(crate) enum Op {
    Children,
    Entry(i32),
    Value,
    Tag,
    Symbol,
    Nested,
    Constant(bool),
    PoolEntry,
}

// Slot 4 points to the original ParsedClass. The factory path has already
// filled the cache and never needs to ask a class model for its pool.
fn pool_entry<R: Read + Seek>(
    class: u32,
    property: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 4, 0, code);
    model_entry(linker, code, |l, c| {
        number(class, abi::NODE, property, Index::Member, l, c)
    })
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    model: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Factories populate the cache directly. Parsed attributes materialize
    // their immutable values on first use, preserving child identity.
    if let Bound(kind) = model {
        let mut locals = vec![PAYLOAD];
        cached(class, 4, code, |code| {
            let state = root_index(model, class, linker, code);
            if kind == Kind::AnnotationDefault {
                locals.extend([ValType::I32; 2]);
                code.push(W::LocalSet(2));
                value(class, state, 2, 3, linker, code);
                return Ok(());
            }
            let items = match kind {
                Kind::RuntimeVisibleParameterAnnotations
                | Kind::RuntimeInvisibleParameterAnnotations => Items::Parameters,
                _ => Items::Annotations,
            };
            list(items, class, state, &mut locals, linker, code)
        })?;
        return Ok(locals);
    }
    match op {
        Op::Children => return children(model, class, linker, code),
        Op::Entry(property) => {
            let slot = if property == abi::VALUE { 3 } else { 2 };
            cached(class, slot, code, |code| {
                let index = match property {
                    abi::NAME => abi::ELEMENT_NAME_INDEX,
                    abi::DESCRIPTOR => abi::TYPE_INDEX,
                    abi::VALUE => abi::CONSTANT_INDEX,
                    _ => unreachable!(),
                };
                pool_entry(class, index, linker, code)
            })?;
            return Ok(vec![PAYLOAD]);
        }
        Op::Symbol => code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(model.builtin(), "className", UTF8, linker)?),
            W::Call(virtual_call(
                Utf8Entry.builtin(),
                "stringValue",
                TEXT,
                linker,
            )?),
            W::Call(static_call(
                class,
                ClassDesc.builtin(),
                "ofDescriptor",
                "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                linker,
            )?),
        ]),
        Op::Nested => {
            cached(class, 2, code, |code| {
                field(class, 0, 0, code);
                field(class, 1, 0, code);
                code.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF)]);
                field(class, 4, 0, code);
                code.extend([W::StructNew(
                    linker.builtin_instance(ParsedAnnotation.builtin()),
                )]);
                Ok(())
            })?;
            return Ok(vec![PAYLOAD]);
        }
        Op::Value => {
            cached(class, 3, code, |code| {
                let state = root_index(model, class, linker, code);
                code.push(W::LocalSet(2));
                value(class, state, 2, 3, linker, code);
                Ok(())
            })?;
            return Ok(vec![PAYLOAD, ValType::I32, ValType::I32]);
        }
        Op::Tag => {
            let ParsedValue(kind) = model else {
                unreachable!()
            };
            code.push(W::I32Const(i32::from(kind.tag())));
        }
        Op::PoolEntry | Op::Constant(_) => {
            let ParsedValue(kind) = model else {
                unreachable!()
            };
            cached(class, 2, code, |code| {
                pool_entry(class, abi::CONSTANT_INDEX, linker, code)
            })?;
            if let Op::Constant(boxed) = op {
                let (owner, name, descriptor) = match kind {
                    A::String => (Utf8Entry, "stringValue", TEXT),
                    A::Long => (LiteralEntry(2), "longValue", "()J"),
                    A::Float => (LiteralEntry(3), "floatValue", "()F"),
                    A::Double => (LiteralEntry(4), "doubleValue", "()D"),
                    _ => (LiteralEntry(1), "intValue", "()I"),
                };
                code.push(W::Call(virtual_call(
                    owner.builtin(),
                    name,
                    descriptor,
                    linker,
                )?));
                match kind {
                    A::Boolean => code.extend([W::I32Eqz, W::I32Eqz]),
                    A::Byte => code.push(W::I32Extend8S),
                    A::Char => code.extend([W::I32Const(65535), W::I32And]),
                    A::Short => code.push(W::I32Extend16S),
                    _ => {}
                }
                if boxed && kind != A::String {
                    code.push(W::Call(
                        linker.wrapper_factory(Primitive::of(kind.tag()).unwrap()),
                    ));
                }
            }
            return Ok(vec![PAYLOAD]);
        }
    }
    Ok(vec![])
}

fn value<R: Read + Seek>(
    class: u32,
    state: u32,
    index: u32,
    tag: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, state, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(abi::NODE),
        W::I32Const(abi::TAG),
        W::LocalGet(index),
        W::Call(linker.import(Import::ClassFileNumber)),
        W::LocalSet(tag),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for &kind in A::ALL {
        code.extend([
            W::LocalGet(tag),
            W::I32Const(i32::from(kind.tag())),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        field(class, state, 0, code);
        code.extend([
            W::LocalGet(index),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
        ]);
        field(class, if state == 1 { 5 } else { 4 }, 0, code);
        code.extend([
            W::StructNew(linker.builtin_instance(ParsedValue(kind).builtin())),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([W::Unreachable, W::End]);
}

// Bound attributes identify an owner in the class model. Nested values
// already carry their node index. Leave the index on the operand stack.
fn root_index<R: Read + Seek>(
    model: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> u32 {
    let Bound(kind) = model else {
        field(class, 1, 0, code);
        return 0;
    };
    let property = match kind {
        Kind::RuntimeVisibleAnnotations => abi::VISIBLE,
        Kind::RuntimeInvisibleAnnotations => abi::INVISIBLE,
        Kind::RuntimeVisibleParameterAnnotations => abi::VISIBLE_PARAMETERS,
        Kind::RuntimeInvisibleParameterAnnotations => abi::INVISIBLE_PARAMETERS,
        Kind::AnnotationDefault => abi::DEFAULT_VALUE,
        _ => unreachable!("annotation attribute"),
    };
    field(class, 1, 0, code);
    code.push(W::RefAsNonNull);
    field(class, 2, 0, code);
    code.push(W::I32Const(property));
    field(class, 3, 0, code);
    code.push(W::Call(linker.import(Import::ClassFileNumber)));
    1
}

#[derive(Clone, Copy)]
enum Items {
    Parameters,
    Annotations,
    Elements,
    Values,
}

fn children<R: Read + Seek>(
    model: Class,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let items = match model {
        ParsedAnnotation => Items::Elements,
        ParsedValue(A::Array) => Items::Values,
        _ => Items::Annotations,
    };
    let mut locals = vec![PAYLOAD];
    let slot = if model == ParsedAnnotation { 3 } else { 2 };
    cached(class, slot, code, |code| {
        let state = root_index(model, class, linker, code);
        list(items, class, state, &mut locals, linker, code)
    })?;
    Ok(locals)
}

// Each parameter has its own immutable list, including empty entries.
fn list<R: Read + Seek>(
    items: Items,
    class: u32,
    state: u32,
    locals: &mut Vec<ValType>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let first = 1 + locals.len() as u32;
    let [array, root, count, pos, child, tag] = [0, 1, 2, 3, 4, 5].map(|i| first + i);
    locals.extend([
        ARRAY,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ]);
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let query = linker.import(Import::ClassFileNumber);
    code.extend([W::LocalSet(root), W::I32Const(0), W::LocalSet(pos)]);
    collections::snapshot_list(linker, code, |linker, code| {
        field(class, state, 0, code);
        code.extend([
            W::RefAsNonNull,
            W::I32Const(abi::NODE),
            W::I32Const(abi::COUNT),
            W::LocalGet(root),
            W::Call(query),
            W::LocalTee(count),
            W::ArrayNewDefault(objects),
            W::LocalSet(array),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(pos),
            W::LocalGet(count),
            W::I32GeU,
            W::BrIf(1),
        ]);
        field(class, state, 0, code);
        code.extend([
            W::RefAsNonNull,
            W::I32Const(abi::NODE),
            W::I32Const(abi::CHILD),
            W::LocalGet(pos),
            W::I32Add,
            W::LocalGet(root),
            W::Call(query),
            W::LocalSet(child),
            W::LocalGet(array),
            cast(objects),
            W::LocalGet(pos),
        ]);
        if matches!(items, Items::Parameters) {
            code.push(W::LocalGet(child));
            list(Items::Annotations, class, state, locals, linker, code)?;
        } else if matches!(items, Items::Values) {
            value(class, state, child, tag, linker, code);
        } else {
            let item = if matches!(items, Items::Elements) {
                ParsedElement
            } else {
                ParsedAnnotation
            };
            field(class, state, 0, code);
            code.extend([
                W::LocalGet(child),
                W::RefNull(NULL_REF),
                W::RefNull(NULL_REF),
            ]);
            field(class, if state == 1 { 5 } else { 4 }, 0, code);
            code.extend([W::StructNew(linker.builtin_instance(item.builtin()))]);
        }
        code.extend([
            W::ArraySet(objects),
            W::LocalGet(pos),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(pos),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(array),
            cast(objects),
        ]);
        Ok(())
    })
}
