//! OpenTelemetry structured log bodies. Each concrete kind stores one guest
//! reference. Lists preserve order, including repeated KeyValue keys.
use super::trace::{STR, call};
use super::*;
use crate::{
    java::classfile::{MethodRef, VARARGS},
    wasm::{
        archive_runtime::Import,
        bytecode::{base64, concat::word, documents::cast, enums, nio, standard},
    },
};
use collections::Class as Collection;
pub(in crate::wasm::bytecode) const TYPE: Builtin = builtin(ValueType);
pub(in crate::wasm::bytecode) const TYPES: &[&str] = &[
    "STRING",
    "BOOLEAN",
    "LONG",
    "DOUBLE",
    "ARRAY",
    "KEY_VALUE_LIST",
    "BYTES",
    "EMPTY",
];
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const ITER: Builtin = Builtin::Collections(Collection::Iterator);
const ENTRY: Builtin = Builtin::Collections(Collection::MapEntry);
const SB: Builtin = Builtin::StringBuilder;
const OBJ: &str = "()Ljava/lang/Object;";
const VAL: &str = "()Lio/opentelemetry/api/common/Value;";
const PAIR: &str =
    "(Ljava/lang/String;Lio/opentelemetry/api/common/Value;)Lio/opentelemetry/api/common/KeyValue;";
const EQ: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Kind {
    Text,
    Bool,
    Long,
    Double,
    Array,
    Pairs,
    Bytes,
    Nothing,
}
use Kind::*;
impl Kind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Text => "io/opentelemetry/api/common/ValueString",
            Bool => "io/opentelemetry/api/common/ValueBoolean",
            Long => "io/opentelemetry/api/common/ValueLong",
            Double => "io/opentelemetry/api/common/ValueDouble",
            Array => "io/opentelemetry/api/common/ValueArray",
            Pairs => "io/opentelemetry/api/common/KeyValueList",
            Bytes => "io/opentelemetry/api/common/ValueBytes",
            Nothing => "io/opentelemetry/api/common/ValueEmpty",
        }
    }
}
pub(in crate::wasm::bytecode) fn classes() -> impl Iterator<Item = Class> {
    [Value, ValueType, Empty, KeyValue, Pair].into_iter().chain(
        [Text, Bool, Long, Double, Array, Pairs, Bytes, Nothing]
            .into_iter()
            .map(Datum),
    )
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Values,
    ValueOf,
    New(Kind),
    Varargs(Kind),
    NewPair,
    Instance,
    Field(u32),
    Type(Class),
    Buffer,
    Format(Class),
    Show(Class),
    Equal(Class),
    Hash(Class),
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor => Self;
        (ValueType,"values","()[Lio/opentelemetry/api/common/ValueType;")=>Self::Values,
        (ValueType,"valueOf","(Ljava/lang/String;)Lio/opentelemetry/api/common/ValueType;")=>Self::ValueOf,
        (Empty,"getInstance","()Lio/opentelemetry/api/common/Empty;")=>Self::Instance,
        (Value,"empty",VAL)=>Self::New(Nothing),
        (Value,"of","(Ljava/lang/String;)Lio/opentelemetry/api/common/Value;")=>Self::New(Text),
        (Value,"of","(Z)Lio/opentelemetry/api/common/Value;")=>Self::New(Bool),
        (Value,"of","(J)Lio/opentelemetry/api/common/Value;")=>Self::New(Long),
        (Value,"of","(D)Lio/opentelemetry/api/common/Value;")=>Self::New(Double),
        (Value,"of","([B)Lio/opentelemetry/api/common/Value;")=>Self::New(Bytes),
        (Value,"of","([Lio/opentelemetry/api/common/Value;)Lio/opentelemetry/api/common/Value;")=>Self::Varargs(Array),
        (Value,"of","([Lio/opentelemetry/api/common/KeyValue;)Lio/opentelemetry/api/common/Value;")=>Self::Varargs(Pairs),
        (Value,"of","(Ljava/util/List;)Lio/opentelemetry/api/common/Value;")=>Self::New(Array),
        (Value,"of","(Ljava/util/Map;)Lio/opentelemetry/api/common/Value;")=>Self::New(Pairs),
        (KeyValue,"of",PAIR)=>Self::NewPair,
        (KeyValue,"getKey",STR)=>Self::Abstract,
        (KeyValue,"getValue",VAL)=>Self::Abstract,
        (Pair,"getKey",STR)=>Self::Field(0),
        (Pair,"getValue",VAL)=>Self::Field(1),
        (Value,"getType","()Lio/opentelemetry/api/common/ValueType;")=>Self::Abstract,
        (Value,"getValue",OBJ)=>Self::Abstract,
        (Value,"asString",STR)=>Self::Abstract,
        (Datum(_),"getType","()Lio/opentelemetry/api/common/ValueType;")=>Self::Type(class),
        (Datum(_),"getValue",OBJ)=>if class==Datum(Bytes){Self::Buffer}else{Self::Field(0)},
        (Datum(_),"asString",STR)=>Self::Format(class),
        (Datum(_) | Pair | Empty,"toString",STR)=>Self::Show(class),
        (Datum(_) | Pair | Empty,"equals",EQ)=>Self::Equal(class),
        (Datum(_) | Pair | Empty,"hashCode","()I")=>Self::Hash(class),
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Varargs(_) => STATIC | VARARGS,
            Self::New(_) | Self::NewPair | Self::Instance | Self::Values | Self::ValueOf => STATIC,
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
            Self::Values => enums::values(TYPE, l, c)?,
            Self::ValueOf => enums::value_of(TYPE, l, c),
            Self::Field(i) => field(class, i, 0, c),
            Self::Instance => singleton(Empty, l, c),
            Self::NewPair => {
                require(0, "Null key", l, c);
                require(1, "Null value", l, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::StructNew(l.builtin_instance(builtin(Pair))),
                ]);
            }
            Self::New(Nothing) => {
                let slot = l.object_constant(builtin(Datum(Nothing)), "INSTANCE").index;
                c.extend([W::GlobalGet(slot), W::RefIsNull, W::If(BlockType::Empty)]);
                singleton(Empty, l, c);
                c.extend([
                    W::StructNew(l.builtin_instance(builtin(Datum(Nothing)))),
                    W::GlobalSet(slot),
                    W::End,
                    W::GlobalGet(slot),
                ]);
            }
            Self::New(k) | Self::Varargs(k) => {
                if !matches!(k, Bool | Long | Double) {
                    require(0, "value must not be null", l, c);
                }
                match k {
                    Array | Pairs => {
                        locals = make_list(class, k, matches!(self, Self::Varargs(_)), l, c)?;
                    }
                    Bytes => {
                        let a = l.classes.load("[B")?;
                        c.extend([
                            W::LocalGet(0),
                            W::LocalGet(0),
                            cast(a),
                            W::ArrayLen,
                            static_call(class, "java/util/Arrays", "copyOf", "([BI)[B", l)?,
                        ]);
                    }
                    _ => {
                        c.push(W::LocalGet(0));
                        attributes::box_value(class, k as usize, l, c)?;
                    }
                }
                c.push(W::StructNew(l.builtin_instance(builtin(Datum(k)))));
            }
            Self::Buffer => {
                field(class, 0, 0, c);
                c.extend([
                    static_call(
                        class,
                        "java/nio/ByteBuffer",
                        "wrap",
                        "([B)Ljava/nio/ByteBuffer;",
                        l,
                    )?,
                    W::Call(virtual_call(
                        Builtin::Nio(nio::Class::ByteBuffer),
                        "asReadOnlyBuffer",
                        "()Ljava/nio/ByteBuffer;",
                        l,
                    )?),
                ]);
            }
            Self::Type(Datum(k)) => {
                let id = l.classes.load_builtin(TYPE);
                c.extend([
                    W::Call(l.initialize(id)),
                    W::GlobalGet(l.object_constant(TYPE, TYPES[k as usize]).index),
                ]);
            }
            Self::Format(Datum(k)) => match k {
                Text => field(class, 0, 0, c),
                Nothing => c.push(W::Call(word("", l))),
                Array | Pairs => return render(class, k == Pairs, l, c),
                Bytes => {
                    c.push(static_call(
                        class,
                        "java/util/Base64",
                        "getEncoder",
                        "()Ljava/util/Base64$Encoder;",
                        l,
                    )?);
                    field(class, 0, 0, c);
                    c.push(W::Call(virtual_call(
                        Builtin::Base64(base64::Class::Encoder),
                        "encodeToString",
                        "([B)Ljava/lang/String;",
                        l,
                    )?));
                }
                _ => {
                    field(class, 0, 0, c);
                    c.push(W::Call(virtual_call(Builtin::Object, "toString", STR, l)?));
                }
            },
            Self::Show(Empty) => c.push(W::Call(word("Empty", l))),
            Self::Show(Pair) => {
                c.push(W::Call(word("KeyValueImpl{key=", l)));
                field(class, 0, 0, c);
                c.push(W::Call(word(", value=", l)));
                field(class, 1, 0, c);
                c.extend([
                    W::Call(virtual_call(Builtin::Object, "toString", STR, l)?),
                    W::Call(word("}", l)),
                    W::Call(l.concatenate_strings(5)),
                ]);
            }
            Self::Show(Datum(k)) => {
                let simple = k.name().rsplit('/').next().unwrap();
                c.extend([
                    W::Call(word(&format!("{simple}{{"), l)),
                    W::LocalGet(0),
                    call(Value, "asString", STR, l)?,
                    W::Call(word("}", l)),
                    W::Call(l.concatenate_strings(3)),
                ]);
            }
            Self::Equal(Datum(Bytes)) => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, 0, 0, c);
                field(class, 0, 1, c);
                c.extend([
                    static_call(class, "java/util/Arrays", "equals", "([B[B)Z", l)?,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Equal(Empty) => c.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]),
            Self::Equal(k) => return baggage::Op::Equal(k).emit(class, l, c),
            Self::Hash(Pair) => return baggage::Op::Hash(Pair).emit(class, l, c),
            Self::Hash(Empty) => c.push(W::I32Const(0)),
            Self::Hash(Datum(Bytes)) => {
                field(class, 0, 0, c);
                c.push(static_call(
                    class,
                    "java/util/Arrays",
                    "hashCode",
                    "([B)I",
                    l,
                )?);
            }
            Self::Hash(Datum(_)) => {
                field(class, 0, 0, c);
                c.push(W::Call(virtual_call(
                    Builtin::Object,
                    "hashCode",
                    "()I",
                    l,
                )?));
            }
            _ => unreachable!(),
        }
        Ok(locals)
    }
}
pub(super) fn require<R: Read + Seek>(
    n: u32,
    msg: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([W::LocalGet(n), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::NullPointerException),
        W::Call(word(msg, l)),
        c,
    );
    c.push(W::End);
}
fn static_call<R: Read + Seek>(
    class: u32,
    owner: &str,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(l.call(
        class,
        &MethodRef {
            class: owner.into(),
            name: name.into(),
            descriptor: desc.into(),
        },
        owner == KeyValue.name(),
    )?))
}

fn iterator<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::Call(virtual_call(
            Builtin::Collections(Collection::Iterable),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::Call(virtual_call(ITER, "next", OBJ, l)?),
        W::LocalSet(3),
    ]);
    Ok(())
}

fn make_list<R: Read + Seek>(
    class: u32,
    k: Kind,
    varargs: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    if varargs {
        let (ty, ctor) = collections::constructor(class, LIST, "(Ljava/util/Collection;)V", l)?;
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(1),
            W::LocalGet(0),
            static_call(
                class,
                "java/util/Arrays",
                "asList",
                "([Ljava/lang/Object;)Ljava/util/List;",
                l,
            )?,
            W::Call(ctor),
            W::LocalGet(1),
        ]);
        locals.push(PAYLOAD);
    } else if k == Array {
        // Value.of(List) is a read-only view, unlike the varargs snapshot.
        c.push(W::LocalGet(0));
    } else {
        let (ty, ctor) = collections::constructor(class, LIST, "()V", l)?;
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(1),
            W::Call(ctor),
            W::LocalGet(0),
            W::Call(virtual_call(
                Builtin::Collections(Collection::Map),
                "entrySet",
                "()Ljava/util/Set;",
                l,
            )?),
        ]);
        iterator(l, c)?;
        c.extend([
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(virtual_call(ENTRY, "getKey", OBJ, l)?),
            W::LocalGet(3),
            W::Call(virtual_call(ENTRY, "getValue", OBJ, l)?),
            static_call(class, KeyValue.name(), "of", PAIR, l)?,
            W::Call(virtual_call(LIST, "add", EQ, l)?),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(1),
        ]);
        locals.extend([PAYLOAD; 3]);
    }
    c.push(baggage::utility(
        class,
        "unmodifiableList",
        "(Ljava/util/List;)Ljava/util/List;",
        l,
    )?);
    Ok(locals)
}

fn quote<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let chars = l.classes.load("[C")?;
    let string = l.runtime_string();
    c.extend(standard::backing(string, chars));
    c.extend([
        W::Call(l.import(Import::JsonQuote)),
        cast(chars),
        W::StructNew(string),
    ]);
    Ok(())
}

// Locals 1..6 hold the builder, iterator, current item, value, type ordinal
// and the rendered text. Only strings, bytes and non-finite doubles are quoted.
fn render<R: Read + Seek>(
    class: u32,
    pairs: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, ctor) = collections::constructor(class, SB, "()V", l)?;
    let append = virtual_call(
        SB,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    let (open, close) = if pairs { ("{", "}") } else { ("[", "]") };
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(1),
        W::Call(ctor),
        W::LocalGet(1),
        W::Call(word(open, l)),
        W::Call(append),
        W::Drop,
    ]);
    field(class, 0, 0, c);
    iterator(l, c)?;
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(SB, "length", "()I", l)?),
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(word(",", l)),
        W::Call(append),
        W::Drop,
        W::End,
    ]);
    nonnull(3, l, c);
    if pairs {
        c.extend([
            W::LocalGet(1),
            W::LocalGet(3),
            call(KeyValue, "getKey", STR, l)?,
        ]);
        quote(l, c)?;
        c.extend([
            W::Call(append),
            W::Call(word(":", l)),
            W::Call(append),
            W::Drop,
            W::LocalGet(3),
            call(KeyValue, "getValue", VAL, l)?,
            W::LocalSet(4),
        ]);
        nonnull(4, l, c);
    } else {
        c.extend([W::LocalGet(3), W::LocalSet(4)]);
    }
    c.extend([
        W::LocalGet(4),
        call(
            Value,
            "getType",
            "()Lio/opentelemetry/api/common/ValueType;",
            l,
        )?,
        W::Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
        W::LocalSet(5),
        W::LocalGet(1),
        W::LocalGet(5),
        W::I32Const(Nothing as i32),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("null", l)),
        W::Else,
        W::LocalGet(4),
        call(Value, "asString", STR, l)?,
        W::LocalSet(6),
        W::LocalGet(5),
        W::I32Const(Text as i32),
        W::I32Eq,
        W::LocalGet(5),
        W::I32Const(Bytes as i32),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(5),
        W::I32Const(Double as i32),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    for (i, s) in ["NaN", "Infinity", "-Infinity"].into_iter().enumerate() {
        c.extend([
            W::LocalGet(6),
            W::Call(word(s, l)),
            W::Call(virtual_call(Builtin::String, "equals", EQ, l)?),
        ]);
        if i != 0 {
            c.push(W::I32Or);
        }
    }
    c.extend([
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Or,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(6),
    ]);
    quote(l, c)?;
    c.extend([
        W::Else,
        W::LocalGet(6),
        W::End,
        W::End,
        W::Call(append),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        W::Call(word(close, l)),
        W::Call(append),
        W::Call(virtual_call(SB, "toString", STR, l)?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}
