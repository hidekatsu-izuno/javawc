//! JMX exceptions and their legacy target accessors.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::Instruction as W;

use crate::{
    java::classfile::{MethodRef, PUBLIC},
    wasm::bytecode::{
        documents::{cast, field},
        concat::word,
        exceptions::{Builtin, THROWABLE_FIELDS},
        instant::static_call,
        link::Linker,
    },
};

use super::{Class, Class::*};

const EMPTY: &str = "()V";
const MESSAGE: &str = "(Ljava/lang/String;)V";
const MESSAGE_CAUSE: &str = "(Ljava/lang/String;Ljava/lang/Throwable;)V";
const EXCEPTION: &str = "(Ljava/lang/Exception;)V";
const EXCEPTION_MESSAGE: &str = "(Ljava/lang/Exception;Ljava/lang/String;)V";
const RUNTIME: &str = "(Ljava/lang/RuntimeException;)V";
const RUNTIME_MESSAGE: &str = "(Ljava/lang/RuntimeException;Ljava/lang/String;)V";
const ERROR: &str = "(Ljava/lang/Error;)V";
const ERROR_MESSAGE: &str = "(Ljava/lang/Error;Ljava/lang/String;)V";
const TARGET: u32 = THROWABLE_FIELDS.len() as u32;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Plain(bool),
    MessageCause,
    RemoteCause,
    Wrap(Class, bool),
    Target,
    Expression(Class),
    Text(&'static str),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Exception | OperationsException | MalformedName | InstanceNotFound | AlreadyExists
            | NotCompliant | AttributeNotFound | InvalidAttribute | Introspection | ServiceNotFound
            | ListenerNotFound | ProviderException | RuntimeBase, "<init>", EMPTY | MESSAGE) => Self::Plain(descriptor == MESSAGE),
        (BadBinaryOperation, "<init>", "(Ljavax/management/ValueExp;)V") => Self::Expression(class),
        (BadBinaryOperation, "getExp", "()Ljavax/management/ValueExp;") => Self::Target,
        (BadBinaryOperation, "toString", "()Ljava/lang/String;") => Self::Text("BadBinaryOpValueExpException: "),
        (BadStringOperation, "<init>", MESSAGE) => Self::Expression(class),
        (BadStringOperation, "toString", "()Ljava/lang/String;") => Self::Text("BadStringOperationException: "),
        (BadAttributeValue | InvalidApplication, "<init>", "(Ljava/lang/Object;)V") => Self::Expression(class),
        (BadAttributeValue, "toString", "()Ljava/lang/String;") => Self::Text("BadAttributeValueException: "),
        (ProviderException,"<init>", MESSAGE_CAUSE) => Self::RemoteCause,
        (ServerErrorException,"<init>","(Ljava/lang/String;Ljava/lang/Error;)V") => Self::RemoteCause,
        (RuntimeBase, "<init>", MESSAGE_CAUSE) => Self::MessageCause,
        (MBeanException | RegistrationException | ReflectionException,
            "<init>", EXCEPTION | EXCEPTION_MESSAGE) => Self::Wrap(class, descriptor == EXCEPTION_MESSAGE),
        (RuntimeOperationsException | RuntimeMBeanException, "<init>", RUNTIME | RUNTIME_MESSAGE) =>
            Self::Wrap(class, descriptor == RUNTIME_MESSAGE),
        (RuntimeErrorException, "<init>", ERROR | ERROR_MESSAGE) =>
            Self::Wrap(class, descriptor == ERROR_MESSAGE),
        (MBeanException | ReflectionException, "getTargetException", "()Ljava/lang/Exception;") =>
            Self::Target,
        (RuntimeOperationsException | RuntimeMBeanException, "getTargetException",
            "()Ljava/lang/RuntimeException;") => Self::Target,
        (RuntimeErrorException, "getTargetError", "()Ljava/lang/Error;") => Self::Target,
        (MBeanException | ReflectionException | RuntimeOperationsException | RuntimeMBeanException
            | ProviderException | ServerErrorException | RuntimeErrorException, "getCause", "()Ljava/lang/Throwable;") => Self::Target,
    }

    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::MessageCause) {
            0
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        if matches!(self, Self::Target) {
            field(class, TARGET, 0, code);
            return Ok(());
        }
        if let Self::Text(prefix) = self {
            code.push(W::Call(word(prefix, linker)));
            field(class, TARGET, 0, code);
            code.extend([
                W::Call(static_call(class, Builtin::String, "valueOf", "(Ljava/lang/Object;)Ljava/lang/String;", linker)?),
                W::Call(linker.concatenate_strings(2)),
            ]);
            return Ok(());
        }
        let parent = linker
            .classes
            .parent(class)
            .context("JMX exception superclass")?;
        let (descriptor, args) = match self {
            Self::Wrap(RegistrationException, false) => (EXCEPTION, &[1][..]),
            Self::Wrap(RegistrationException, true) => (EXCEPTION_MESSAGE, &[1, 2][..]),
            Self::Plain(false) | Self::Expression(_) | Self::Wrap(_, false) => (EMPTY, &[][..]),
            Self::Plain(true) | Self::RemoteCause => (MESSAGE, &[1][..]),
            Self::MessageCause => (MESSAGE_CAUSE, &[1, 2][..]),
            Self::Wrap(_, true) => (MESSAGE, &[2][..]),
            Self::Target | Self::Text(_) => unreachable!(),
        };
        let reference = MethodRef {
            class: linker.classes.name(parent).to_owned(),
            name: "<init>".into(),
            descriptor: descriptor.into(),
        };
        let ctor = linker
            .construct(class, &reference, parent, class)?
            .context("JMX exception superclass constructor")?;
        code.push(W::LocalGet(0));
        code.extend(args.iter().copied().map(W::LocalGet));
        code.push(W::Call(ctor));
        // BadAttributeValueExpException snapshots text at construction. The
        // binary-operation exception instead retains the original ValueExp.
        if matches!(self, Self::Expression(BadAttributeValue)) {
            code.extend([
                W::LocalGet(1), W::RefIsNull, W::I32Eqz, W::If(wasm_encoder::BlockType::Empty),
                W::LocalGet(1), W::Call(linker.object_to_string()?), W::LocalSet(1), W::End,
            ]);
        }
        if matches!(self, Self::RemoteCause | Self::Expression(_))
            || matches!(self, Self::Wrap(owner, _) if owner != RegistrationException)
        {
            code.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(if matches!(self, Self::RemoteCause) {
                    2
                } else {
                    1
                }),
                W::StructSet {
                    struct_type_index: class,
                    field_index: TARGET,
                },
            ]);
        }
        Ok(())
    }
}
