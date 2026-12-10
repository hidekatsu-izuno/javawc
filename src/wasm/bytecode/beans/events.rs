//! Event values and listener dispatch used by bound bean properties.

use super::*;
use crate::wasm::bytecode::{builder::TextBuilder, concat::word, exceptions};
use wasm_encoder::BlockType;

pub(super) const SOURCE: u32 = 0;
const PROPERTY_NAME: u32 = 1;
const OLD: u32 = 2;
const NEW: u32 = 3;
const PROPAGATION: u32 = 4;
const EVENT: Builtin = Builtin::Beans(EventObject);
const PROPERTY_EVENT: Builtin = Builtin::Beans(PropertyChangeEvent);
const VETO_EVENT: u32 = exceptions::THROWABLE_FIELDS.len() as u32;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Event,
    Property,
    Veto,
    Get(u32),
    SetPropagation,
    Text(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (EventObject, "<init>", SET_OBJECT) => Self::Event,
        (EventObject, "getSource", GET_OBJECT) => Self::Get(SOURCE),
        (EventObject, "toString", GET_STRING) => Self::Text(false),
        (PropertyChangeEvent, "<init>", "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V") => Self::Property,
        (PropertyChangeEvent, "getPropertyName", GET_STRING) => Self::Get(PROPERTY_NAME),
        (PropertyChangeEvent, "getOldValue", GET_OBJECT) => Self::Get(OLD),
        (PropertyChangeEvent, "getNewValue", GET_OBJECT) => Self::Get(NEW),
        (PropertyChangeEvent, "getPropagationId", GET_OBJECT) => Self::Get(PROPAGATION),
        (PropertyChangeEvent, "setPropagationId", SET_OBJECT) => Self::SetPropagation,
        (PropertyChangeEvent, "toString", GET_STRING) => Self::Text(true),
        (PropertyVetoException, "<init>", "(Ljava/lang/String;Ljava/beans/PropertyChangeEvent;)V") => Self::Veto,
        (PropertyVetoException, "getPropertyChangeEvent", "()Ljava/beans/PropertyChangeEvent;") => Self::Get(VETO_EVENT),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Event => {
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                let exception = linker.exception(Builtin::IllegalArgumentException);
                let message = word("null source", linker);
                exceptions::throw_new_with_message(exception, W::Call(message), code);
                code.push(W::End);
                code.extend(set(class, SOURCE, W::LocalGet(1)));
            }
            Self::Property => {
                let parent = linker.classes.load_builtin(EVENT);
                let constructor = linker
                    .construct(
                        class,
                        &reference(EVENT, "<init>", SET_OBJECT),
                        parent,
                        class,
                    )?
                    .expect("EventObject constructor");
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(constructor)]);
                for (field, argument) in [(PROPERTY_NAME, 2), (OLD, 3), (NEW, 4)] {
                    code.extend(set(class, field, W::LocalGet(argument)));
                }
            }
            Self::Get(field) => code.extend(get(class, field, 0)),
            Self::Veto => {
                let parent = linker.classes.load_builtin(Builtin::Exception);
                let constructor = linker
                    .construct(
                        class,
                        &reference(Builtin::Exception, "<init>", SET_STRING),
                        parent,
                        class,
                    )?
                    .expect("Exception message constructor");
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(constructor)]);
                code.extend(set(class, VETO_EVENT, W::LocalGet(2)));
            }
            Self::SetPropagation => code.extend(set(class, PROPAGATION, W::LocalGet(1))),
            Self::Text(property) => return text(class, property, linker, code),
        }
        Ok(Vec::new())
    }
}

fn text<R: Read + Seek>(
    class: u32,
    property: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let builder = TextBuilder::start(1, linker, code)?;
    let get_class = virtual_call(Builtin::Object, "getClass", GET_CLASS, linker)?;
    let name = virtual_call(Builtin::Class, "getName", GET_STRING, linker)?;
    let stringify = call(
        OBJECT,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    builder.append([W::LocalGet(0), W::Call(get_class), W::Call(name)], code);
    if property {
        let property_name = virtual_call(PROPERTY_EVENT, "getPropertyName", GET_STRING, linker)?;
        builder.append([W::Call(word("[propertyName=", linker))], code);
        builder.append(
            [W::LocalGet(0), W::Call(property_name), W::Call(stringify)],
            code,
        );
        let indexed_event = Builtin::Beans(IndexedPropertyChangeEvent);
        let indexed = linker.classes.load_builtin(indexed_event);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(indexed)),
            W::If(BlockType::Empty),
        ]);
        let index = virtual_call(indexed_event, "getIndex", "()I", linker)?;
        let text = call(
            OBJECT,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        builder.append([W::Call(word("; index=", linker))], code);
        builder.append([W::LocalGet(0), W::Call(index), W::Call(text)], code);
        code.push(W::End);
        for (prefix, getter, descriptor) in [
            ("; oldValue=", "getOldValue", GET_OBJECT),
            ("; newValue=", "getNewValue", GET_OBJECT),
            ("; propagationId=", "getPropagationId", GET_OBJECT),
            ("; source=", "getSource", GET_OBJECT),
        ] {
            let getter = virtual_call(PROPERTY_EVENT, getter, descriptor, linker)?;
            builder.append([W::Call(word(prefix, linker))], code);
            builder.append([W::LocalGet(0), W::Call(getter), W::Call(stringify)], code);
        }
    } else {
        builder.append([W::Call(word("[source=", linker))], code);
        let mut value = get(class, SOURCE, 0).to_vec();
        value.push(W::Call(stringify));
        builder.append(value, code);
    }
    builder.append([W::Call(word("]", linker))], code);
    builder.finish(code);
    Ok(vec![PAYLOAD])
}
