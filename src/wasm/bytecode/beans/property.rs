//! A property's accessor Methods and validated type.

pub(super) mod indexed;
mod create_editor;
use super::*;
pub(super) const INDEXED_NAMED: &str = "(Ljava/lang/String;Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const INDEXED_METHODS: &str = "(Ljava/lang/String;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)V";
use crate::wasm::bytecode::{
    boxing::Primitive, builder::TextBuilder, concat::word, link::NULL_REF,
};
use wasm_encoder::BlockType;

const PROPERTY: Builtin = Builtin::Beans(PropertyDescriptor);
const FEATURE: Builtin = Builtin::Beans(FeatureDescriptor);
const INTROSPECTOR: Builtin = Builtin::Beans(Introspector);
const SET_METHOD: &str = "(Ljava/lang/reflect/Method;)V";
const FIND_TYPE: &str = "(Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)Ljava/lang/Class;";
pub(super) const DEFAULT_CTOR: &str = "(Ljava/lang/String;Ljava/lang/Class;)V";
pub(super) const NAMED_CTOR: &str =
    "(Ljava/lang/String;Ljava/lang/Class;Ljava/lang/String;Ljava/lang/String;)V";
pub(super) const METHOD_CTOR: &str =
    "(Ljava/lang/String;Ljava/lang/reflect/Method;Ljava/lang/reflect/Method;)V";
pub(super) const READ: u32 = feature::FIELDS.len() as u32;
pub(super) const WRITE: u32 = READ + 1;
pub(super) const TYPE: u32 = READ + 2;
pub(super) const EDITOR: u32 = READ + 3;
pub(super) const BOUND: u32 = READ + 4;
pub(super) const CONSTRAINED: u32 = READ + 5;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    IndexedConventional,
    IndexedInit(bool),
    IndexedSetter(bool),
    IndexedType,
    IndexedEquals,
    IndexedHash,
    Conventional,
    Named,
    Methods,
    CreateEditor,
    Field(u32, bool),
    SetAccessor(bool),
    Type,
    Equals,
    Hash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (IndexedPropertyDescriptor, "<init>", DEFAULT_CTOR) => Self::IndexedConventional,
        (IndexedPropertyDescriptor, "<init>", INDEXED_NAMED) => Self::IndexedInit(true),
        (IndexedPropertyDescriptor, "<init>", INDEXED_METHODS) => Self::IndexedInit(false),
        (IndexedPropertyDescriptor, "getIndexedReadMethod", GET_METHOD) => Self::Field(indexed::READ, false),
        (IndexedPropertyDescriptor, "getIndexedWriteMethod", GET_METHOD) => Self::Field(indexed::WRITE, false),
        (IndexedPropertyDescriptor, "getIndexedPropertyType", GET_CLASS) => Self::Field(indexed::TYPE, false),
        (IndexedPropertyDescriptor, "setIndexedReadMethod", SET_METHOD) => Self::IndexedSetter(false),
        (IndexedPropertyDescriptor, "setIndexedWriteMethod", SET_METHOD) => Self::IndexedSetter(true),
        (IndexedPropertyDescriptor, "findIndexedPropertyType", FIND_TYPE) => Self::IndexedType,
        (IndexedPropertyDescriptor, "equals", EQUALS) => Self::IndexedEquals,
        (IndexedPropertyDescriptor, "hashCode", "()I") => Self::IndexedHash,
        (PropertyDescriptor, "<init>", DEFAULT_CTOR) => Self::Conventional,
        (PropertyDescriptor, "<init>", NAMED_CTOR) => Self::Named,
        (PropertyDescriptor, "<init>", METHOD_CTOR) => Self::Methods,
        (PropertyDescriptor, "getReadMethod", GET_METHOD) => Self::Field(READ, false),
        (PropertyDescriptor, "getWriteMethod", GET_METHOD) => Self::Field(WRITE, false),
        (PropertyDescriptor, "getPropertyType", GET_CLASS) => Self::Field(TYPE, false),
        (PropertyDescriptor, "createPropertyEditor", "(Ljava/lang/Object;)Ljava/beans/PropertyEditor;") => Self::CreateEditor,
        (PropertyDescriptor, "getPropertyEditorClass", GET_CLASS) => Self::Field(EDITOR, false),
        (PropertyDescriptor, "setPropertyEditorClass", "(Ljava/lang/Class;)V") => Self::Field(EDITOR, true),
        (PropertyDescriptor, "isBound", "()Z") => Self::Field(BOUND, false),
        (PropertyDescriptor, "setBound", "(Z)V") => Self::Field(BOUND, true),
        (PropertyDescriptor, "isConstrained", "()Z") => Self::Field(CONSTRAINED, false),
        (PropertyDescriptor, "setConstrained", "(Z)V") => Self::Field(CONSTRAINED, true),
        (PropertyDescriptor, "setReadMethod", SET_METHOD) => Self::SetAccessor(false),
        (PropertyDescriptor, "setWriteMethod", SET_METHOD) => Self::SetAccessor(true),
        (PropertyDescriptor, "findPropertyType", FIND_TYPE) => Self::Type,
        (PropertyDescriptor, "equals", EQUALS) => Self::Equals,
        (PropertyDescriptor, "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn synchronized(self) -> bool {
        matches!(
            self,
            Self::SetAccessor(_)
                | Self::IndexedSetter(_)
                | Self::Field(
                    READ | WRITE | TYPE | indexed::READ | indexed::WRITE | indexed::TYPE,
                    false
                )
        )
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::CreateEditor => create_editor::emit(linker, code),
            Self::IndexedConventional => indexed::conventional(class, linker, code),
            Self::IndexedInit(named) => indexed::init(class, named, linker, code),
            Self::IndexedSetter(write) => indexed::setter(class, write, linker, code),
            Self::IndexedType => indexed::property_type(class, linker, code),
            Self::IndexedEquals => indexed::equals(class, linker, code),
            Self::IndexedHash => indexed::hash(class, linker, code),
            Self::Conventional => conventional(class, linker, code),
            Self::Named => named(class, linker, code),
            Self::Methods => {
                setup(class, false, linker, code)?;
                for (name, argument) in [("setReadMethod", 2), ("setWriteMethod", 3)] {
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(argument),
                        W::Call(virtual_call(PROPERTY, name, SET_METHOD, linker)?),
                    ]);
                }
                Ok(Vec::new())
            }
            Self::Field(field, write) => {
                if write {
                    code.extend(set(class, field, W::LocalGet(1)));
                } else {
                    code.extend(get(class, field, 0));
                }
                Ok(Vec::new())
            }
            Self::SetAccessor(write) => set_accessor(class, write, linker, code),
            Self::Type => property_type(linker, code),
            Self::Equals => equals(class, linker, code),
            Self::Hash => hash(class, linker, code),
        }
    }
}

fn validate_name<R: Read + Seek>(
    bean: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if bean {
        code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
        throw(
            W::Call(word("Target Bean class is null", linker)),
            linker,
            code,
        );
        code.push(W::End);
    }
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(1),
        W::Call(empty),
        W::End,
        W::If(BlockType::Empty),
    ]);
    throw(W::Call(word("bad property name", linker)), linker, code);
    code.push(W::End);
    Ok(())
}

fn setup<R: Read + Seek>(
    class: u32,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let parent = linker.classes.load_builtin(FEATURE);
    let ctor = linker
        .construct(class, &reference(FEATURE, "<init>", "()V"), parent, class)?
        .expect("FeatureDescriptor constructor");
    code.extend([W::LocalGet(0), W::Call(ctor)]);
    validate_name(named, linker, code)?;
    if named {
        let equal = virtual_call(Builtin::String, "equals", EQUALS, linker)?;
        for argument in [3, 4] {
            code.extend([
                W::Call(word("", linker)),
                W::LocalGet(argument),
                W::Call(equal),
                W::If(BlockType::Empty),
            ]);
            throw(
                W::Call(word(
                    "read or write method name should not be the empty string",
                    linker,
                )),
                linker,
                code,
            );
            code.push(W::End);
        }
    }
    let set_name = virtual_call(FEATURE, "setName", SET_STRING, linker)?;
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(set_name)]);
    Ok(())
}

fn conventional<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    validate_name(true, linker, code)?;
    let target = linker.classes.load_builtin(PROPERTY);
    let ctor = linker
        .construct(
            class,
            &reference(PROPERTY, "<init>", NAMED_CTOR),
            target,
            class,
        )?
        .expect("named PropertyDescriptor constructor");
    code.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
    lookup::prefixed_name("is", 1, linker, code)?;
    lookup::prefixed_name("set", 1, linker, code)?;
    code.push(W::Call(ctor));
    Ok(Vec::new())
}

fn named<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MEMBER: u32 = 5;
    const PARAM: u32 = 6;
    const MESSAGE: u32 = 7;
    setup(class, true, linker, code)?;
    let find = call(class, INTROSPECTOR, "findMethod", lookup::FIND, linker)?;
    let set_read = virtual_call(PROPERTY, "setReadMethod", SET_METHOD, linker)?;
    let set_write = virtual_call(PROPERTY, "setWriteMethod", SET_METHOD, linker)?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let class_array = linker.classes.load("[Ljava/lang/Class;")?;
    let void = linker.primitive_mirror(Primitive::Void).1;
    code.extend([
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::Call(find),
        W::LocalTee(MEMBER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(2),
    ]);
    lookup::prefixed_name("get", 1, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::Call(find),
        W::LocalSet(MEMBER),
        W::End,
        W::LocalGet(MEMBER),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    missing(3, MESSAGE, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(MEMBER),
        W::Call(set_read),
        W::End,
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32Const(1),
    ]);
    code.extend(get(class, TYPE, 0));
    code.extend([
        W::LocalTee(PARAM),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(PARAM),
        W::ArrayNewFixed {
            array_type_index: class_array,
            array_size: 1,
        },
        W::End,
        W::Call(find),
        W::LocalTee(MEMBER),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(MEMBER),
        W::Call(returns),
        W::Call(void),
        W::RefEq,
        W::I32Eqz,
        W::End,
        W::If(BlockType::Empty),
    ]);
    missing(4, MESSAGE, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(MEMBER),
        W::Call(set_write),
        W::End,
    ]);
    let listener = linker
        .classes
        .load_builtin(Builtin::Beans(PropertyChangeListener));
    let listener = linker.class_mirror(listener).1;
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
        W::Call(word("addPropertyChangeListener", linker)),
        W::I32Const(1),
        W::Call(listener),
        W::ArrayNewFixed {
            array_type_index: class_array,
            array_size: 1,
        },
        W::Call(find),
        W::RefIsNull,
        W::I32Eqz,
        W::StructSet {
            struct_type_index: class,
            field_index: BOUND,
        },
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn missing<R: Read + Seek>(
    name: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    message("Method not found: ", name, local, linker, code)
}

fn message<R: Read + Seek>(
    prefix: &str,
    suffix: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let concatenate = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::Call(word(prefix, linker)),
        W::LocalGet(suffix),
        W::Call(concatenate),
        W::LocalSet(local),
    ]);
    throw(W::LocalGet(local), linker, code);
    Ok(())
}

fn set_accessor<R: Read + Seek>(
    class: u32,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (property_type, _) = linker.special_call(
        class,
        &reference(PROPERTY, "findPropertyType", FIND_TYPE),
        false,
    )?;
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(0)]);
    if write {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(PROPERTY, "getReadMethod", GET_METHOD, linker)?),
            W::LocalGet(1),
        ]);
    } else {
        code.push(W::LocalGet(1));
        code.extend(get(class, WRITE, 0));
    }
    code.extend([
        W::Call(property_type),
        W::StructSet {
            struct_type_index: class,
            field_index: TYPE,
        },
    ]);
    code.extend(set(class, if write { WRITE } else { READ }, W::LocalGet(1)));
    set_transient(0, 1, 2, linker, code)?;
    Ok(vec![PAYLOAD])
}

pub(super) fn set_transient<R: Read + Seek>(
    descriptor: u32,
    accessor: u32,
    annotation_value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let transient = Builtin::Annotation(crate::wasm::bytecode::annotation::Class::BeanTransient);
    let annotation = linker.classes.load_builtin(transient);
    let mirror = linker.class_mirror(annotation).1;
    let read_annotation = virtual_call(
        Builtin::Method,
        "getAnnotation",
        "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
        linker,
    )?;
    let existing = virtual_call(
        FEATURE,
        "getValue",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        linker,
    )?;
    let set = virtual_call(
        FEATURE,
        "setValue",
        "(Ljava/lang/String;Ljava/lang/Object;)V",
        linker,
    )?;
    let value = virtual_call(transient, "value", "()Z", linker)?;
    let box_boolean = linker.wrapper_factory(Primitive::Boolean);
    let key = word("transient", linker);
    code.extend([
        W::LocalGet(accessor),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(accessor),
        W::Call(mirror),
        W::Call(read_annotation),
        W::LocalTee(annotation_value),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(descriptor),
        W::Call(key),
        W::Call(existing),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(descriptor),
        W::Call(key),
        W::LocalGet(annotation_value),
        W::Call(value),
        W::Call(box_boolean),
        W::Call(set),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn property_type<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TYPE: u32 = 3;
    const PARAM: u32 = 4;
    const MESSAGE: u32 = 5;
    let arity = virtual_call(Builtin::Method, "getParameterCount", "()I", linker)?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let write_params = virtual_call(
        Builtin::Method,
        "getParameterTypes",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    let name = virtual_call(Builtin::Method, "getName", GET_STRING, linker)?;
    let text = virtual_call(Builtin::Method, "toString", GET_STRING, linker)?;
    let concatenate = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let void = linker.primitive_mirror(Primitive::Void).1;
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(arity),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(text),
        W::LocalSet(MESSAGE),
    ]);
    message(
        "bad read method arg count: ",
        MESSAGE,
        MESSAGE,
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(returns),
        W::LocalTee(TYPE),
        W::Call(void),
        W::RefEq,
        W::If(BlockType::Empty),
        W::Call(word("read method ", linker)),
        W::LocalGet(1),
        W::Call(name),
        W::Call(concatenate),
        W::Call(word(" returns void", linker)),
        W::Call(concatenate),
        W::LocalSet(MESSAGE),
    ]);
    throw(W::LocalGet(MESSAGE), linker, code);
    code.extend([
        W::End,
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(arity),
        W::I32Const(1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(text),
        W::LocalSet(MESSAGE),
    ]);
    message(
        "bad write method arg count: ",
        MESSAGE,
        MESSAGE,
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::LocalGet(2),
        W::Call(write_params),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(PARAM),
        W::LocalGet(TYPE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PARAM),
        W::LocalGet(TYPE),
        W::Call(assignable),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw(
        W::Call(word("type mismatch between read and write methods", linker)),
        linker,
        code,
    );
    code.extend([
        W::End,
        W::End,
        W::LocalGet(PARAM),
        W::LocalSet(TYPE),
        W::End,
        W::LocalGet(TYPE),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let same = call(
        OBJECT,
        Builtin::Objects,
        "equals",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
    ]);
    return_false(code);
    for getter in ["getReadMethod", "getWriteMethod"] {
        let get = virtual_call(PROPERTY, getter, GET_METHOD, linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(get),
            W::LocalGet(1),
            W::Call(get),
            W::Call(same),
            W::I32Eqz,
        ]);
        return_false(code);
    }
    for getter in ["getPropertyType", "getPropertyEditorClass"] {
        let get = virtual_call(PROPERTY, getter, GET_CLASS, linker)?;
        code.extend([
            W::LocalGet(0),
            W::Call(get),
            W::LocalGet(1),
            W::Call(get),
            W::RefEq,
            W::I32Eqz,
        ]);
        return_false(code);
    }
    for (field, getter) in [(BOUND, "isBound"), (CONSTRAINED, "isConstrained")] {
        let is = virtual_call(PROPERTY, getter, "()Z", linker)?;
        code.extend(get(class, field, 0));
        code.extend([W::LocalGet(1), W::Call(is), W::I32Ne]);
        return_false(code);
    }
    code.push(W::I32Const(1));
    Ok(Vec::new())
}

fn return_false(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let hash = call(
        OBJECT,
        Builtin::Objects,
        "hashCode",
        "(Ljava/lang/Object;)I",
        linker,
    )?;
    let method_name = virtual_call(Builtin::Method, "getName", GET_STRING, linker)?;
    code.push(W::I32Const(7));
    for (name, descriptor) in [
        ("getPropertyType", GET_CLASS),
        ("getReadMethod", GET_METHOD),
        ("getWriteMethod", GET_METHOD),
        ("getPropertyEditorClass", GET_CLASS),
    ] {
        let getter = virtual_call(PROPERTY, name, descriptor, linker)?;
        code.extend([
            W::I32Const(37),
            W::I32Mul,
            W::LocalGet(0),
            W::Call(getter),
            W::Call(hash),
            W::I32Add,
        ]);
    }
    for field in [WRITE, READ] {
        code.extend([W::I32Const(37), W::I32Mul]);
        code.extend(get(class, field, 0));
        code.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(1),
            W::Call(method_name),
            W::Call(hash),
            W::End,
            W::I32Add,
        ]);
    }
    let name = virtual_call(FEATURE, "getName", GET_STRING, linker)?;
    let name_hash = virtual_call(Builtin::String, "hashCode", "()I", linker)?;
    code.extend([
        W::I32Const(37),
        W::I32Mul,
        W::LocalGet(0),
        W::Call(name),
        W::Call(name_hash),
        W::I32Add,
    ]);
    for field in [BOUND, CONSTRAINED] {
        code.extend([W::I32Const(37), W::I32Mul]);
        code.extend(get(class, field, 0));
        code.push(W::I32Add);
    }
    Ok(vec![PAYLOAD])
}

pub(super) fn append_text<R: Read + Seek>(
    builder: &TextBuilder,
    class: u32,
    stringify: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    for (label, field) in [("; bound", BOUND), ("; constrained", CONSTRAINED)] {
        code.extend(get(class, field, 0));
        code.push(W::If(BlockType::Empty));
        builder.append([W::Call(word(label, linker))], code);
        code.push(W::End);
    }
    for (label, field) in [
        ("; propertyEditorClass=", EDITOR),
        ("; propertyType=", TYPE),
        ("; readMethod=", READ),
        ("; writeMethod=", WRITE),
    ] {
        feature::append_field(builder, class, label, field, 2, stringify, linker, code);
    }
    let indexed_class = linker.classes.load_builtin(indexed::INDEXED);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(indexed_class)),
        W::If(BlockType::Empty),
    ]);
    for (label, field) in [
        ("; indexedPropertyType=", indexed::TYPE),
        ("; indexedReadMethod=", indexed::READ),
        ("; indexedWriteMethod=", indexed::WRITE),
    ] {
        feature::append_field(
            builder,
            indexed_class,
            label,
            field,
            2,
            stringify,
            linker,
            code,
        );
    }
    code.push(W::End);
}
