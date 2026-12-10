//! Guest exception matching and Servlet error request attributes.

use std::io::{Read, Seek};

use anyhow::{Result, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{
        archive_runtime::{self as abi, Import},
        bytecode::{
            Body, Signature, Value,
            arrays::ARRAY_HEAP,
            boxing::Primitive,
            classes::OBJECT,
            concat,
            exceptions::{self, Builtin, PAYLOAD},
            link::{Linker, NULL_REF},
            standard,
        },
    },
};

use super::{
    Class,
    emit::{cast, get, set, virtual_method},
};

const TOKEN: u32 = 0;
const REQUEST: u32 = 1;
const RESPONSE: u32 = 2;
const FAILURE: u32 = 3;
const ROOT: u32 = 4;
const LOCATION: u32 = 5;
const MESSAGE: u32 = 6;
const SLOT: u32 = 7;
const STATUS: u32 = 8;
const PAGE_FAILURE: u32 = 9;
const TEXT: u32 = 10;
const NULL_ARRAY: ValType = ValType::Ref(RefType {
    nullable: true,
    heap_type: ARRAY_HEAP,
});
pub(super) const SET_ATTRIBUTE: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
pub(super) const EXCEPTION_ATTRIBUTE: &str = "jakarta.servlet.error.exception";
const ATTR: [&str; 8] = abi::SERVLET_ERROR_ATTRIBUTES;

pub(super) struct Plan {
    request: u32,
    response: u32,
    dispatch: u32,
    throwable: u32,
    servlet_exception: u32,
    root_cause: u32,
    get_class: u32,
    get_message: u32,
    begin: u32,
    is_committed: u32,
    end: u32,
    guest_text: u32,
    chars: u32,
    string: u32,
    value_of: u32,
    set_attribute: u32,
    rules: Vec<(u32, u32)>,
    attributes: [u32; ATTR.len()],
    text_fields: [u32; 5],
}

impl Plan {
    pub fn new<R: Read + Seek>(
        pages: Vec<(String, String)>,
        request: u32,
        response: u32,
        dispatch: u32,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let throwable = linker.classes.load_builtin(Builtin::Throwable);
        let mut rules = Vec::new();
        for (name, location) in pages {
            let exception = linker.classes.load(&name.replace('.', "/"))?;
            ensure!(
                linker.classes.is_assignable(exception, throwable),
                "{name} in an error-page must be a Throwable"
            );
            rules.push((exception, concat::word(&location, linker)));
        }
        rules.sort_by_key(|&(class, _)| std::cmp::Reverse(linker.classes.ancestors(class).count()));
        let servlet_exception = linker
            .classes
            .load_builtin(Builtin::Servlet(Class::Exception));
        let root_cause = virtual_method(
            OBJECT,
            Class::Exception,
            "getRootCause",
            "()Ljava/lang/Throwable;",
            linker,
        )?;
        let set_attribute = virtual_method(
            OBJECT,
            Class::Request,
            "setAttribute",
            SET_ATTRIBUTE,
            linker,
        )?;
        let class = MethodRef {
            class: Builtin::Object.name().into(),
            name: "getClass".into(),
            descriptor: "()Ljava/lang/Class;".into(),
        };
        let message = MethodRef {
            class: Builtin::Throwable.name().into(),
            name: "getMessage".into(),
            descriptor: "()Ljava/lang/String;".into(),
        };
        let get_class = linker.virtual_call(OBJECT, &class, false)?.0;
        let get_message = linker.virtual_call(OBJECT, &message, false)?.0;
        let value_of = linker.call(
            OBJECT,
            &MethodRef {
                class: Builtin::Wrapper(Primitive::Int).name().into(),
                name: "valueOf".into(),
                descriptor: "(I)Ljava/lang/Integer;".into(),
            },
            false,
        )?;
        Ok(Self {
            request,
            response,
            dispatch,
            throwable,
            servlet_exception,
            root_cause,
            get_class,
            get_message,
            begin: linker.import(Import::ServletErrorBegin),
            is_committed: linker.import(Import::ServletIsCommitted),
            end: linker.import(Import::ServletErrorEnd),
            guest_text: linker.import(Import::ServletText),
            chars: linker.classes.load("[C")?,
            string: linker.runtime_string(),
            value_of,
            set_attribute,
            rules,
            attributes: ATTR
                .map(|name| concat::word(&format!("jakarta.servlet.error.{name}"), linker)),
            text_fields: [ATTR[2], ATTR[4], ATTR[5], ATTR[6], ATTR[7]]
                .map(|name| concat::word(name, linker)),
        })
    }

    pub fn emit(&self) -> (Signature, Body) {
        let mut code = vec![
            W::LocalGet(FAILURE),
            W::LocalTee(ROOT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(FAILURE),
            W::RefTestNonNull(HeapType::Concrete(self.servlet_exception)),
            W::If(BlockType::Empty),
            W::LocalGet(FAILURE),
            W::Call(self.root_cause),
            W::LocalTee(ROOT),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(FAILURE),
            W::LocalSet(ROOT),
            W::End,
            W::End,
        ];
        self.match_location(FAILURE, &mut code);
        code.extend([W::LocalGet(LOCATION), W::RefIsNull, W::If(BlockType::Empty)]);
        self.match_location(ROOT, &mut code);
        code.extend([
            W::End,
            W::LocalGet(LOCATION),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(FAILURE),
            W::LocalSet(ROOT),
            W::Else,
            W::LocalGet(FAILURE),
            W::Call(self.get_message),
            W::LocalSet(MESSAGE),
            W::End,
            W::End,
            W::LocalGet(TOKEN),
        ]);
        optional_chars(LOCATION, self.string, self.chars, &mut code);
        optional_chars(MESSAGE, self.string, self.chars, &mut code);
        code.extend([
            W::LocalGet(FAILURE),
            W::RefIsNull,
            W::I32Eqz,
            W::I32Const(abi::SERVLET_ERROR_EXCEPTION_ALLOW_COMMITTED),
            W::I32Mul,
            W::Call(self.begin),
            W::LocalSet(STATUS),
            W::LocalTee(SLOT),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::LocalGet(FAILURE),
            W::Return,
            W::End,
            W::Block(BlockType::Empty),
        ]);
        exceptions::open_catch(&mut code);
        // A forward error page gets a fresh writer; an included page retains
        // the enclosing response writer and its encoding state.
        code.extend([
            W::LocalGet(TOKEN),
            W::Call(self.is_committed),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(RESPONSE),
            cast(self.response),
            W::RefNull(NULL_REF),
            set(self.response, 1),
            W::End,
        ]);
        self.attributes(&mut code);
        code.extend([
            W::LocalGet(SLOT),
            W::LocalGet(TOKEN),
            W::LocalGet(REQUEST),
            W::LocalGet(RESPONSE),
            W::Call(self.dispatch),
            W::Br(2),
        ]);
        exceptions::close_catch(&mut code);
        code.extend([
            W::LocalSet(PAGE_FAILURE),
            W::End,
            W::LocalGet(TOKEN),
            W::LocalGet(PAGE_FAILURE),
            W::RefIsNull,
            W::Call(self.end),
            W::LocalGet(PAGE_FAILURE),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(FAILURE),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(PAGE_FAILURE),
            W::Else,
            W::LocalGet(FAILURE),
            W::End,
            W::End,
            W::End,
        ]);
        let signature = Signature {
            params: vec![
                Value::Long,
                Value::Ref(self.request),
                Value::Ref(self.response),
                Value::Ref(self.throwable),
            ],
            result: Some(Value::Ref(self.throwable)),
        };
        (
            signature,
            Body::new(
                [
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    PAYLOAD,
                ],
                code,
            ),
        )
    }

    fn match_location(&self, value: u32, code: &mut Vec<W<'static>>) {
        code.push(W::Block(BlockType::Empty));
        for &(exception, location) in &self.rules {
            code.extend([
                W::LocalGet(value),
                W::RefTestNonNull(HeapType::Concrete(exception)),
                W::If(BlockType::Empty),
                W::Call(location),
                W::LocalSet(LOCATION),
                W::Br(1),
                W::End,
            ]);
        }
        code.push(W::End);
    }

    fn attributes(&self, code: &mut Vec<W<'static>>) {
        let receiver = |code: &mut Vec<W<'static>>, name: u32| {
            code.extend([W::LocalGet(REQUEST), W::Call(name)]);
        };
        receiver(code, self.attributes[0]);
        code.extend([
            W::LocalGet(STATUS),
            W::Call(self.value_of),
            W::Call(self.set_attribute),
        ]);
        code.extend([
            W::LocalGet(ROOT),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(LOCATION),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        receiver(code, self.attributes[1]);
        code.extend([
            W::LocalGet(ROOT),
            W::Call(self.get_class),
            W::Call(self.set_attribute),
            W::End,
        ]);
        receiver(code, self.attributes[3]);
        code.extend([W::LocalGet(ROOT), W::Call(self.set_attribute), W::End]);

        let names = [2, 4, 5, 6, 7].map(|index| self.attributes[index]);
        for (name, field) in names.into_iter().zip(self.text_fields) {
            receiver(code, name);
            code.extend([
                W::LocalGet(TOKEN),
                W::I32Const(abi::SERVLET_ERROR_ATTRIBUTE),
            ]);
            code.push(W::Call(field));
            code.extend(standard::backing(self.string, self.chars));
            code.extend([
                W::I32Const(0),
                W::ArrayNewDefault(self.chars),
                W::Call(self.guest_text),
                W::LocalTee(TEXT),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
                W::LocalGet(TEXT),
                W::StructNew(self.string),
                W::End,
                W::Call(self.set_attribute),
            ]);
        }
    }
}

pub(super) fn send_error<R: Read + Seek>(
    class: u32,
    message: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let result = if message { 3 } else { 2 };
    code.extend(get(class, 0, 0));
    code.push(W::LocalGet(1));
    if message {
        optional_chars(2, string, chars, &mut code);
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    code.extend([
        W::Call(linker.import(Import::ServletSendError)),
        W::LocalTee(result),
        W::I32Const(1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::I32Const(abi::DISPATCH_NOT_FOUND),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalArgumentException),
    ));
    code.push(W::End);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.extend([W::End, W::End]);
    Ok(Body::new([ValType::I32], code))
}

pub(super) fn canonical_attribute<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let equals = linker.string_equals();
    code.push(W::Block(BlockType::Empty));
    let fields: &[&str] = if linker.has_servlet_error_pages() {
        &ATTR
    } else {
        &["exception"]
    };
    for field in fields {
        let legacy = concat::word(&format!("javax.servlet.error.{field}"), linker);
        let current = concat::word(&format!("jakarta.servlet.error.{field}"), linker);
        code.extend([
            W::LocalGet(local),
            W::Call(legacy),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::Call(current),
            W::LocalSet(local),
            W::Br(1),
            W::End,
        ]);
    }
    code.push(W::End);
}

fn optional_chars(local: u32, string: u32, chars: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(NULL_ARRAY)),
        W::RefNull(ARRAY_HEAP),
        W::Else,
    ]);
    code.extend(standard::text(local, string, chars));
    code.push(W::End);
}
