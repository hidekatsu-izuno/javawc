//! JavaBeans property editors with headless defaults.
use super::*;
use crate::wasm::bytecode::{collections, concat, documents::nonnull, exceptions, link::NULL_REF};
use wasm_encoder::BlockType;

const EDITOR: Builtin = Builtin::Beans(PropertyEditorSupport);
const LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const SOURCE: u32 = 0;
const ENUM_TYPE: u32 = 0;
const VALUE: u32 = 1;
const LISTENERS: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Get(u32),
    Source,
    Value,
    Text,
    Parse,
    Initialization,
    Null,
    False,
    Paint,
    Listener(bool),
    Fire,
    EnumValue,
    EnumText(bool),
    EnumParse,
    EnumTags,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (EnumEditor, "getTags", "()[Ljava/lang/String;") => Self::EnumTags,
        (EnumEditor, "setValue", SET_OBJECT) => Self::EnumValue,
        (EnumEditor, "getAsText", GET_STRING) => Self::EnumText(false),
        (EnumEditor, "getJavaInitializationString", GET_STRING) => Self::EnumText(true),
        (EnumEditor, "setAsText", SET_STRING) => Self::EnumParse,
        (PropertyEditorSupport, "<init>", "()V" | SET_OBJECT) => Self::Init(descriptor == SET_OBJECT),
        (PropertyEditorSupport, "getSource", GET_OBJECT) => Self::Get(SOURCE),
        (PropertyEditorSupport, "setSource", SET_OBJECT) => Self::Source,
        (PropertyEditorSupport, "firePropertyChange", "()V") => Self::Fire,
        (PropertyEditor | PropertyEditorSupport | EnumEditor, "getValue", GET_OBJECT) => Self::Get(VALUE),
        (PropertyEditor | PropertyEditorSupport, "setValue", SET_OBJECT) => Self::Value,
        (PropertyEditor | PropertyEditorSupport, "getAsText", GET_STRING) => Self::Text,
        (PropertyEditor | PropertyEditorSupport, "setAsText", SET_STRING) => Self::Parse,
        (PropertyEditor | PropertyEditorSupport, "getJavaInitializationString", GET_STRING) => Self::Initialization,
        (PropertyEditor | PropertyEditorSupport, "getTags", "()[Ljava/lang/String;") => Self::Null,
        (PropertyEditor | PropertyEditorSupport | EnumEditor, "getCustomEditor", "()Ljava/awt/Component;") => Self::Null,
        (PropertyEditor | PropertyEditorSupport | EnumEditor, "isPaintable" | "supportsCustomEditor", "()Z") => Self::False,
        (PropertyEditor | PropertyEditorSupport | EnumEditor, "paintValue", "(Ljava/awt/Graphics;Ljava/awt/Rectangle;)V") => Self::Paint,
        (PropertyEditor | PropertyEditorSupport | EnumEditor, "addPropertyChangeListener" | "removePropertyChangeListener", "(Ljava/beans/PropertyChangeListener;)V") => Self::Listener(name == "addPropertyChangeListener"),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(explicit) => {
                if explicit {
                    nonnull(1, linker, code);
                }
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(u32::from(explicit)),
                    W::Call(virtual_call(EDITOR, "setSource", SET_OBJECT, linker)?),
                ]);
            }
            Self::Get(field) => code.extend(get(class, field, 0)),
            Self::Source => code.extend(set(class, SOURCE, W::LocalGet(1))),
            Self::Value => {
                code.extend(set(class, VALUE, W::LocalGet(1)));
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(EDITOR, "firePropertyChange", "()V", linker)?),
                ]);
            }
            Self::Text => {
                code.extend(get(class, VALUE, 0));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "toString",
                        GET_STRING,
                        linker,
                    )?),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Parse => {
                code.extend(get(class, VALUE, 0));
                code.extend([
                    W::RefTestNonNull(HeapType::Concrete(linker.runtime_string())),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(EDITOR, "setValue", SET_OBJECT, linker)?),
                    W::Return,
                    W::End,
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::LocalGet(1),
                    code,
                );
            }
            Self::Initialization => code.push(W::Call(concat::word("???", linker))),
            Self::Null => code.push(W::RefNull(NULL_REF)),
            Self::False => code.push(W::I32Const(0)),
            Self::Paint => {}
            Self::Listener(add) => {
                code.extend(get(class, LISTENERS, 0));
                code.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
                if add {
                    change_support::construct(class, LIST, "()V", 2, [], linker, code)?;
                    code.extend(set(class, LISTENERS, W::LocalGet(2)));
                } else {
                    code.push(W::Return);
                }
                code.extend([
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        LIST,
                        if add { "add" } else { "remove" },
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::Drop,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::EnumParse => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                code.extend(get(class, ENUM_TYPE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(crate::wasm::bytecode::instant::static_call(
                        class,
                        Builtin::Enum,
                        "valueOf",
                        "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
                        linker,
                    )?),
                    W::End,
                    W::Call(virtual_call(
                        Builtin::Beans(EnumEditor),
                        "setValue",
                        SET_OBJECT,
                        linker,
                    )?),
                ]);
            }
            Self::EnumText(init) => {
                code.extend(get(class, VALUE, 0));
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    if init {
                        W::Call(concat::word("null", linker))
                    } else {
                        W::RefNull(NULL_REF)
                    },
                    W::Return,
                    W::End,
                ]);
                if init {
                    code.extend(get(class, ENUM_TYPE, 0));
                    code.extend([
                        W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, linker)?),
                        W::Call(concat::word(".", linker)),
                    ]);
                }
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Enum, "name", GET_STRING, linker)?),
                ]);
                if init {
                    code.push(W::Call(linker.concatenate_strings(3)));
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::EnumTags => {
                let strings = linker.classes.load("[Ljava/lang/String;")?;
                // getEnumConstants preserves the concrete enum array type.
                let objects = linker.classes.reference_array().expect("reference array");
                code.extend(get(class, ENUM_TYPE, 0));
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Class,
                        "getEnumConstants",
                        "()[Ljava/lang/Object;",
                        linker,
                    )?),
                    W::LocalTee(1),
                    cast(objects),
                    W::ArrayLen,
                    W::ArrayNewDefault(strings),
                    W::LocalSet(2),
                ]);
                change_support::for_each(
                    objects,
                    1,
                    3,
                    [
                        W::LocalGet(2),
                        cast(strings),
                        W::LocalGet(3),
                        W::LocalGet(1),
                        cast(objects),
                        W::LocalGet(3),
                        W::ArrayGet(objects),
                        W::Call(virtual_call(Builtin::Enum, "name", GET_STRING, linker)?),
                        W::ArraySet(strings),
                    ],
                    code,
                );
                code.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Fire | Self::EnumValue => {
                let is_enum = matches!(self, Self::EnumValue);
                // Enum setters preserve both event values across listener calls.
                let list = if is_enum { 3 } else { 1 };
                if is_enum {
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(get(class, ENUM_TYPE, 0));
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(Builtin::Class, "isInstance", EQUALS, linker)?),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::Call(concat::word("Unsupported value: ", linker)),
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Object,
                            "toString",
                            GET_STRING,
                            linker,
                        )?),
                        W::Call(linker.concatenate_strings(2)),
                        W::LocalSet(2),
                    ]);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalArgumentException),
                        W::LocalGet(2),
                        code,
                    );
                    code.extend([W::End, W::End]);
                    code.extend(get(class, VALUE, 0));
                    code.extend([
                        W::LocalTee(2),
                        W::LocalGet(1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::Return,
                        W::End,
                    ]);
                    code.extend(set(class, VALUE, W::LocalGet(1)));
                }
                let event = Builtin::Beans(PropertyChangeEvent);
                let ty = linker.builtin_instance(event);
                let init=linker.construct(class,&reference(event,"<init>","(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V"),ty,ty)?.expect("PropertyChangeEvent constructor");
                let array = linker.classes.load("[Ljava/lang/Object;")?;
                let notify = virtual_call(
                    Builtin::Beans(PropertyChangeListener),
                    "propertyChange",
                    "(Ljava/beans/PropertyChangeEvent;)V",
                    linker,
                )?;
                code.extend(get(class, LISTENERS, 0));
                code.extend([
                    W::LocalTee(list),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::LocalGet(list),
                    W::Call(virtual_call(
                        LIST,
                        "toArray",
                        "()[Ljava/lang/Object;",
                        linker,
                    )?),
                    W::LocalSet(list),
                    W::StructNewDefault(ty),
                    W::LocalTee(list + 1),
                ]);
                if is_enum {
                    code.extend([
                        W::LocalGet(0),
                        W::RefNull(NULL_REF),
                        W::LocalGet(2),
                        W::LocalGet(1),
                    ]);
                } else {
                    code.extend(get(class, SOURCE, 0));
                    code.extend([
                        W::RefNull(NULL_REF),
                        W::RefNull(NULL_REF),
                        W::RefNull(NULL_REF),
                    ]);
                }
                code.push(W::Call(init));
                change_support::for_each(
                    array,
                    list,
                    list + 2,
                    [
                        W::LocalGet(list),
                        cast(array),
                        W::LocalGet(list + 2),
                        W::ArrayGet(array),
                        W::LocalGet(list + 1),
                        W::Call(notify),
                    ],
                    code,
                );
                if is_enum {
                    return Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]);
                }
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
        }
        Ok(vec![])
    }
}
