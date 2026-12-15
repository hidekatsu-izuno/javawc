//! A builder replaces values by name. A snapshot compares both name and
//! type, so the previous typed key no longer finds a replacement.
use super::trace::{STR, call};
use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{concat::word, documents::cast, enums},
};
use collections::Class as Collection;

pub(in crate::wasm::bytecode) const TYPE: Builtin = builtin(AttributeType);
pub(in crate::wasm::bytecode) const TYPES: &[&str] = &[
    "STRING",
    "BOOLEAN",
    "LONG",
    "DOUBLE",
    "STRING_ARRAY",
    "BOOLEAN_ARRAY",
    "LONG_ARRAY",
    "DOUBLE_ARRAY",
    "VALUE",
];
const TREE: Builtin = Builtin::Collections(Collection::TreeMap);
const MAP: Builtin = Builtin::Collections(Collection::Map);
const LINKED: Builtin = Builtin::Collections(Collection::LinkedHashMap);
const FOR_EACH: &str = "(Ljava/util/function/BiConsumer;)V";
const ATTRS: &str = "()Lio/opentelemetry/api/common/Attributes;";
const BUILDER: &str = "()Lio/opentelemetry/api/common/AttributesBuilder;";
const PUT: &str = "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/AttributesBuilder;";
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Chain,
    Abstract,
    Values,
    ValueOf,
    Key(usize),
    Field(u32),
    Compare,
    Equals(bool),
    Hash(bool),
    Empty,
    Of(u32),
    Builder(bool),
    Build,
    Get,
    Visit,
    Size(bool),
    Put,
    PutAll,
    Accept,
    Remove(bool),
    Typed(usize),
    Int,
    Items,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor => Self;
        (AttrKeyImpl,"toString",STR) => Self::Field(0),
        (AttrKeyImpl | AttrsImpl,"equals",EQUALS) => Self::Equals(class==AttrKeyImpl),
        (AttrKeyImpl | AttrsImpl,"hashCode","()I") => Self::Hash(class==AttrKeyImpl),
        (KeyOrder,"compare","(Ljava/lang/Object;Ljava/lang/Object;)I") => Self::Compare,
        (AttrsBuilderImpl,"accept","(Ljava/lang/Object;Ljava/lang/Object;)V") => Self::Accept,
        (Attributes, "get", "(Lio/opentelemetry/api/common/AttributeKey;)Ljava/lang/Object;") => Self::Abstract,
        (AttrsImpl, "get", "(Lio/opentelemetry/api/common/AttributeKey;)Ljava/lang/Object;") => Self::Get,
        (Attributes, "forEach", "(Ljava/util/function/BiConsumer;)V") => Self::Abstract,
        (AttrsImpl, "forEach", "(Ljava/util/function/BiConsumer;)V") => Self::Visit,
        (Attributes, "size", "()I") => Self::Abstract,
        (AttrsImpl, "size", "()I") => Self::Size(false),
        (Attributes, "isEmpty", "()Z") => Self::Abstract,
        (AttrsImpl, "isEmpty", "()Z") => Self::Size(true),
        (Attributes, "asMap", "()Ljava/util/Map;") => Self::Abstract,
        (AttrsImpl, "asMap", "()Ljava/util/Map;") => Self::Field(0),
        (Attributes, "empty", "()Lio/opentelemetry/api/common/Attributes;") => Self::Empty,
        (Attributes, "of", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/Attributes;") => Self::Of(1),
        (Attributes, "of", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/Attributes;") => Self::Of(2),
        (Attributes, "of", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/Attributes;") => Self::Of(3),
        (Attributes, "of", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/Attributes;") => Self::Of(4),
        (Attributes, "of", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/Attributes;") => Self::Of(5),
        (Attributes, "of", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/Attributes;") => Self::Of(6),
        (Attributes, "builder", "()Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Builder(false),
        (Attributes, "toBuilder", "()Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Abstract,
        (AttrsImpl, "toBuilder", "()Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Builder(true),
        (AttributesBuilder, "build", "()Lio/opentelemetry/api/common/Attributes;") => Self::Abstract,
        (AttrsBuilderImpl, "build", "()Lio/opentelemetry/api/common/Attributes;") => Self::Build,
        (AttributesBuilder, "put", "(Lio/opentelemetry/api/common/AttributeKey;I)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Abstract,
        (AttrsBuilderImpl, "put", "(Lio/opentelemetry/api/common/AttributeKey;I)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Int,
        (AttributesBuilder, "put", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Abstract,
        (AttrsBuilderImpl, "put", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Put,
        (AttributesBuilder, "put", "(Ljava/lang/String;Ljava/lang/String;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(0),
        (AttributesBuilder, "put", "(Ljava/lang/String;J)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(2),
        (AttributesBuilder, "put", "(Ljava/lang/String;D)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(3),
        (AttributesBuilder, "put", "(Ljava/lang/String;Z)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(1),
        (AttributesBuilder, "put", "(Ljava/lang/String;[Ljava/lang/String;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(4),
        (AttributesBuilder, "put", "(Lio/opentelemetry/api/common/AttributeKey;[Ljava/lang/Object;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Items,
        (AttributesBuilder, "put", "(Ljava/lang/String;[J)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(6),
        (AttributesBuilder, "put", "(Ljava/lang/String;[D)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(7),
        (AttributesBuilder, "put", "(Ljava/lang/String;[Z)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(5),
        (AttributesBuilder, "put", "(Ljava/lang/String;Lio/opentelemetry/api/common/Value;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Typed(8),
        (AttributesBuilder, "putAll", "(Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Abstract,
        (AttrsBuilderImpl, "putAll", "(Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::PutAll,
        (AttributesBuilder, "remove", "(Lio/opentelemetry/api/common/AttributeKey;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Chain,
        (AttrsBuilderImpl, "remove", "(Lio/opentelemetry/api/common/AttributeKey;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Remove(false),
        (AttributesBuilder, "removeIf", "(Ljava/util/function/Predicate;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Chain,
        (AttrsBuilderImpl, "removeIf", "(Ljava/util/function/Predicate;)Lio/opentelemetry/api/common/AttributesBuilder;") => Self::Remove(true),
        (AttributeKey, "getKey", "()Ljava/lang/String;") => Self::Abstract,
        (AttrKeyImpl, "getKey", "()Ljava/lang/String;") => Self::Field(0),
        (AttributeKey, "getType", "()Lio/opentelemetry/api/common/AttributeType;") => Self::Abstract,
        (AttrKeyImpl, "getType", "()Lio/opentelemetry/api/common/AttributeType;") => Self::Field(1),
        (AttributeKey, "stringKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(0),
        (AttributeKey, "booleanKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(1),
        (AttributeKey, "longKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(2),
        (AttributeKey, "doubleKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(3),
        (AttributeKey, "stringArrayKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(4),
        (AttributeKey, "booleanArrayKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(5),
        (AttributeKey, "longArrayKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(6),
        (AttributeKey, "doubleArrayKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(7),
        (AttributeKey, "valueKey", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeKey;") => Self::Key(8),
        (AttributeType, "values", "()[Lio/opentelemetry/api/common/AttributeType;") => Self::Values,
        (AttributeType, "valueOf", "(Ljava/lang/String;)Lio/opentelemetry/api/common/AttributeType;") => Self::ValueOf,
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Builder(false)
            | Self::Values
            | Self::ValueOf
            | Self::Key(_)
            | Self::Empty
            | Self::Of(_) => STATIC,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Chain => c.push(W::LocalGet(0)),
            Self::Values => enums::values(TYPE, l, c)?,
            Self::ValueOf => enums::value_of(TYPE, l, c),
            Self::Key(i) => key(i, 0, l, c),
            Self::Field(i) => field(class, i, 0, c),
            Self::Compare => {
                for n in [1, 2] {
                    c.extend([W::LocalGet(n), call(AttributeKey, "getKey", STR, l)?]);
                }
                c.push(W::Call(virtual_call(
                    Builtin::String,
                    "compareTo",
                    "(Ljava/lang/String;)I",
                    l,
                )?));
            }
            Self::Equals(k) | Self::Hash(k) => {
                let kind = if k { AttrKeyImpl } else { AttrsImpl };
                let op = if matches!(self, Self::Equals(_)) {
                    baggage::Op::Equal(kind)
                } else {
                    baggage::Op::Hash(kind)
                };
                return op.emit(class, l, c);
            }
            Self::Builder(copy) => {
                let tmp = u32::from(copy);
                let (ty, ctor) =
                    collections::constructor(class, TREE, "(Ljava/util/Comparator;)V", l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(tmp)]);
                singleton(KeyOrder, l, c);
                c.push(W::Call(ctor));
                if copy {
                    c.push(W::LocalGet(tmp));
                    field(class, 0, 0, c);
                    c.push(W::Call(virtual_call(
                        MAP,
                        "putAll",
                        "(Ljava/util/Map;)V",
                        l,
                    )?));
                }
                c.extend([
                    W::LocalGet(tmp),
                    W::StructNew(l.builtin_instance(builtin(AttrsBuilderImpl))),
                ]);
                locals.push(PAYLOAD);
            }
            Self::Build => {
                let (ty, ctor) = collections::constructor(class, LINKED, "(Ljava/util/Map;)V", l)?;
                c.extend([W::StructNewDefault(ty), W::LocalTee(1)]);
                field(class, 0, 0, c);
                c.extend([
                    W::Call(ctor),
                    W::LocalGet(1),
                    baggage::utility(
                        class,
                        "unmodifiableMap",
                        "(Ljava/util/Map;)Ljava/util/Map;",
                        l,
                    )?,
                    W::StructNew(l.builtin_instance(builtin(AttrsImpl))),
                ]);
                locals.push(PAYLOAD);
            }
            Self::Empty => {
                let slot = l.object_constant(builtin(Attributes), "EMPTY").index;
                c.extend([
                    W::GlobalGet(slot),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    baggage::utility(class, "emptyMap", "()Ljava/util/Map;", l)?,
                    W::StructNew(l.builtin_instance(builtin(AttrsImpl))),
                    W::GlobalSet(slot),
                    W::End,
                    W::GlobalGet(slot),
                ]);
            }
            Self::Of(n) => {
                c.push(W::Call(l.call(
                    class,
                    &MethodRef {
                        class: Attributes.name().into(),
                        name: "builder".into(),
                        descriptor: BUILDER.into(),
                    },
                    true,
                )?));
                for i in 0..n {
                    c.extend([
                        W::LocalGet(2 * i),
                        W::LocalGet(2 * i + 1),
                        call(AttributesBuilder, "put", PUT, l)?,
                    ]);
                }
                c.push(call(AttributesBuilder, "build", ATTRS, l)?);
            }
            Self::Get | Self::Visit | Self::Size(_) => {
                field(class, 0, 0, c);
                let (name, desc) = match self {
                    Self::Get => ("get", LOOKUP),
                    Self::Visit => ("forEach", FOR_EACH),
                    Self::Size(true) => ("isEmpty", "()Z"),
                    _ => ("size", "()I"),
                };
                if matches!(self, Self::Get | Self::Visit) {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(virtual_call(MAP, name, desc, l)?));
            }
            Self::Accept => c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                call(AttributesBuilder, "put", PUT, l)?,
                W::Drop,
            ]),
            Self::Put => {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    call(AttributeKey, "getKey", STR, l)?,
                    W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                // TreeMap.put retains the original key, even when its type changes.
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(MAP, "remove", LOOKUP, l)?),
                    W::Drop,
                ]);
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        MAP,
                        "put",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::Drop,
                    W::LocalGet(0),
                ]);
            }
            Self::PutAll | Self::Remove(_) => {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                if let Self::Remove(filter) = self {
                    field(class, 0, 0, c);
                    if filter {
                        c.extend([
                            W::Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
                            W::LocalGet(1),
                            W::Call(virtual_call(
                                Builtin::Collections(Collection::Collection),
                                "removeIf",
                                "(Ljava/util/function/Predicate;)Z",
                                l,
                            )?),
                        ]);
                    } else {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(MAP, "remove", LOOKUP, l)?),
                        ]);
                    }
                    c.push(W::Drop);
                } else {
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(0),
                        call(Attributes, "forEach", FOR_EACH, l)?,
                    ]);
                }
                c.extend([W::End, W::LocalGet(0)]);
            }
            Self::Typed(_) | Self::Int | Self::Items => {
                c.push(W::LocalGet(0));
                if let Self::Typed(i) = self {
                    key(i, 1, l, c);
                } else {
                    c.push(W::LocalGet(1));
                }
                match self {
                    Self::Typed(4..=7) | Self::Items => {
                        let i = if let Self::Typed(i) = self { i - 4 } else { 0 };
                        items(class, i, l, c)?;
                        if i != 0 {
                            locals.extend([PAYLOAD, ValType::I32]);
                        }
                    }
                    Self::Int => {
                        c.extend([W::LocalGet(2), W::I64ExtendI32S]);
                        box_value(class, 2, l, c)?;
                    }
                    Self::Typed(i) => {
                        c.push(W::LocalGet(2));
                        box_value(class, i, l, c)?;
                    }
                    _ => unreachable!(),
                }
                c.push(call(AttributesBuilder, "put", PUT, l)?);
            }
        }
        Ok(locals)
    }
}
pub(super) fn key<R: Read + Seek>(i: usize, n: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let ty = l.classes.load_builtin(TYPE);
    c.extend([
        W::LocalGet(n),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("", l)),
        W::Else,
        W::LocalGet(n),
        W::End,
        W::Call(l.initialize(ty)),
        W::GlobalGet(l.object_constant(TYPE, TYPES[i]).index),
        W::StructNew(l.builtin_instance(builtin(AttrKeyImpl))),
    ]);
}
pub(super) fn box_value<R: Read + Seek>(
    class: u32,
    i: usize,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (owner, desc) = match i {
        1 => ("java/lang/Boolean", "(Z)Ljava/lang/Boolean;"),
        2 => ("java/lang/Long", "(J)Ljava/lang/Long;"),
        3 => ("java/lang/Double", "(D)Ljava/lang/Double;"),
        _ => return Ok(()),
    };
    c.push(W::Call(l.call(
        class,
        &MethodRef {
            class: owner.into(),
            name: "valueOf".into(),
            descriptor: desc.into(),
        },
        false,
    )?));
    Ok(())
}
fn items<R: Read + Seek>(
    class: u32,
    i: usize,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);
    // Reference varargs retain their backing array. Primitive varargs use
    // a new boxed array, but both lists support set() and reject add().
    if i == 0 {
        c.push(W::LocalGet(2));
    } else {
        let (src, dst) = match i {
            1 => ("[Z", "[Ljava/lang/Boolean;"),
            2 => ("[J", "[Ljava/lang/Long;"),
            3 => ("[D", "[Ljava/lang/Double;"),
            _ => unreachable!(),
        };
        let array = l.classes.load(src)?;
        let boxed = l.classes.load(dst)?;
        c.extend([
            W::LocalGet(2),
            cast(array),
            W::ArrayLen,
            W::ArrayNewDefault(boxed),
            W::LocalSet(3),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(4),
            W::LocalGet(2),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(3),
            cast(boxed),
            W::LocalGet(4),
            W::LocalGet(2),
            cast(array),
            W::LocalGet(4),
            if i == 1 {
                W::ArrayGetU(array)
            } else {
                W::ArrayGet(array)
            },
        ]);
        box_value(class, i, l, c)?;
        c.extend([
            W::ArraySet(boxed),
            W::LocalGet(4),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(4),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(3),
        ]);
    }
    c.push(W::Call(l.call(
        class,
        &MethodRef {
            class: "java/util/Arrays".into(),
            name: "asList".into(),
            descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
        },
        false,
    )?));
    Ok(())
}
