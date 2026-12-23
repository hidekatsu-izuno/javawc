//! Java callback dispatch for AccessController and its checked exception.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, NATIVE, STATIC, VARARGS};

use super::Class;
use crate::wasm::bytecode::{
    concat,
    documents::{cast, field, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    language,
    link::{Linker, NULL_REF},
};

const PLAIN: &str = "java/security/PrivilegedAction";
pub(in crate::wasm::bytecode) const CHECKED: &str = "java/security/PrivilegedExceptionAction";
const RUN: &str = "()Ljava/lang/Object;";
const CONTROLLER: Builtin = Builtin::Language(language::Class::AccessController);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct ControllerMethod {
    checked: bool,
    parameters: u32,
    combiner: bool,
}

struct Signature {
    name: &'static str,
    descriptor: &'static str,
    generic: &'static str,
    operation: ControllerMethod,
}

macro_rules! signature {
    ($checked:literal, $action:literal, $name:literal, $parameters:literal, $tail:literal, $combiner:literal) => {
        Signature {
            name: $name,
            descriptor: concat!(
                "(Ljava/security/",
                $action,
                ";",
                $tail,
                ")Ljava/lang/Object;"
            ),
            generic: concat!(
                "<T:Ljava/lang/Object;>(Ljava/security/",
                $action,
                "<TT;>;",
                $tail,
                ")TT;"
            ),
            operation: ControllerMethod {
                checked: $checked,
                parameters: $parameters,
                combiner: $combiner,
            },
        }
    };
}

macro_rules! overloads {
    ($name:literal, $parameters:literal, $tail:literal, $combiner:literal) => {
        [
            signature!(
                false,
                "PrivilegedAction",
                $name,
                $parameters,
                $tail,
                $combiner
            ),
            signature!(
                true,
                "PrivilegedExceptionAction",
                $name,
                $parameters,
                $tail,
                $combiner
            ),
        ]
    };
}

const SIGNATURES: [[Signature; 2]; 5] = [
    overloads!("doPrivileged", 1, "", false),
    overloads!("doPrivilegedWithCombiner", 1, "", true),
    overloads!(
        "doPrivileged",
        2,
        "Ljava/security/AccessControlContext;",
        false
    ),
    overloads!(
        "doPrivileged",
        3,
        "Ljava/security/AccessControlContext;[Ljava/security/Permission;",
        false
    ),
    overloads!(
        "doPrivilegedWithCombiner",
        3,
        "Ljava/security/AccessControlContext;[Ljava/security/Permission;",
        true
    ),
];

fn signature(name: &str, descriptor: &str) -> Option<&'static Signature> {
    SIGNATURES
        .iter()
        .flatten()
        .find(|method| method.name == name && method.descriptor == descriptor)
}

pub(in crate::wasm::bytecode) fn method_signature(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static str> {
    match owner {
        "java/security/AccessController" => Some(signature(name, descriptor)?.generic),
        PLAIN | CHECKED if name == "run" && descriptor == RUN => Some("()TT;"),
        _ => None,
    }
}

impl ControllerMethod {
    pub fn find(builtin: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        if builtin == CONTROLLER {
            return Some(signature(name, descriptor)?.operation);
        }
        None
    }

    pub fn signatures(builtin: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        SIGNATURES
            .iter()
            .flatten()
            .filter(move |_| builtin == CONTROLLER)
            .map(|method| (method.name, method.descriptor))
    }

    pub fn flags(self, release: u16) -> u16 {
        STATIC
            | if self.parameters == 3 {
                VARARGS
            } else if release <= 11 && !self.combiner {
                NATIVE
            } else {
                0
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        owner: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let release = linker.classes.target_release();
        let class = if self.checked { CHECKED } else { PLAIN };
        let method = MethodRef {
            class: class.into(),
            name: "run".into(),
            descriptor: RUN.into(),
        };
        let (invoke, _) = linker.virtual_call(owner, &method, true)?;
        let mut locals = Vec::new();
        if self.parameters == 3 && release < 24 {
            check_permissions(self.parameters, linker, code)?;
            locals.push(ValType::I32);
        }
        code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
        let npe = linker.exception(Builtin::NullPointerException);
        let message = match release {
            ..=11 => Some("Null action"),
            24.. if self.checked => Some(
                "Cannot invoke \"java.security.PrivilegedExceptionAction.run()\" because \"action\" is null",
            ),
            24.. => Some(
                "Cannot invoke \"java.security.PrivilegedAction.run()\" because \"action\" is null",
            ),
            _ => None,
        };
        if let Some(message) = message {
            exceptions::throw_new_with_message(npe, W::Call(concat::word(message, linker)), code);
        } else {
            code.extend(exceptions::throw_new(npe));
        }
        code.push(W::End);

        if !self.checked {
            code.extend([W::LocalGet(0), W::Call(invoke)]);
            return Ok(locals);
        }

        exceptions::open_catch(code);
        code.extend([W::LocalGet(0), W::Call(invoke), W::Return]);
        exceptions::close_catch(code);
        let failure = self.parameters + locals.len() as u32;
        let exception = linker.classes.load_builtin(Builtin::Exception);
        let runtime_exception = linker.classes.load_builtin(Builtin::RuntimeException);
        let wrapper = linker.exception(Class::PrivilegedException.builtin());
        code.extend([
            W::LocalTee(failure),
            W::RefTestNonNull(HeapType::Concrete(exception)),
            W::LocalGet(failure),
            W::RefTestNonNull(HeapType::Concrete(runtime_exception)),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::new_throwable(
            wrapper,
            W::LocalGet(failure),
            W::RefNull(NULL_REF),
            true,
        ));
        code.extend([W::Throw(TAG), W::End, W::LocalGet(failure), W::Throw(TAG)]);
        locals.push(PAYLOAD);
        Ok(locals)
    }
}

fn check_permissions<R: Read + Seek>(
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const PERMISSIONS: u32 = 2;
    let npe = linker.exception(Builtin::NullPointerException);
    let array = linker.classes.load("[Ljava/security/Permission;")?;
    code.extend([
        W::LocalGet(PERMISSIONS),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        npe,
        W::Call(concat::word("null permissions parameter", linker)),
        code,
    );
    code.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(PERMISSIONS),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PERMISSIONS),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        npe,
        W::Call(concat::word("permission can't be null", linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum ExceptionMethod {
    Init,
    GetException,
    LegacyCause,
    ToString,
}

impl ExceptionMethod {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::PrivilegedException, "<init>", "(Ljava/lang/Exception;)V") => Self::Init,
        (Class::PrivilegedException, "getCause", "()Ljava/lang/Throwable;") => Self::LegacyCause,
        (Class::PrivilegedException, "getException", "()Ljava/lang/Exception;") => Self::GetException,
        (Class::PrivilegedException, "toString", "()Ljava/lang/String;") => Self::ToString,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    exceptions::set_cause(class),
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(exceptions::CAUSE_LOCKED),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: exceptions::FLAGS_FIELD,
                    },
                ]);
            }
            Self::GetException if linker.classes.target_release() >= 17 => {
                exceptions::super_cause(linker, code)?;
            }
            Self::GetException | Self::LegacyCause => {
                field(class, exceptions::CAUSE_FIELD, 0, code)
            }
            Self::ToString => {
                const CAUSE: u32 = 1;
                const NAME: u32 = 2;
                let get_class =
                    virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
                let get_name =
                    virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
                let to_string = linker.object_to_string()?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(get_class),
                    W::Call(get_name),
                    W::LocalSet(NAME),
                ]);
                field(class, exceptions::CAUSE_FIELD, 0, code);
                code.extend([
                    W::LocalTee(CAUSE),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(NAME),
                    W::Return,
                    W::End,
                    W::LocalGet(NAME),
                    W::Call(concat::word(": ", linker)),
                    W::LocalGet(CAUSE),
                    W::Call(to_string),
                    W::Call(linker.concatenate_strings(3)),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
        }
        Ok(Vec::new())
    }
}
