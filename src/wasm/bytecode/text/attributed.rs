//! Attribute cursors share the immutable runs, but have independent UTF-16 positions.
use super::*;
use crate::wasm::archive_runtime::{
    decimal_format::FIELDS,
    message_format::{DATE_BASE, DATE_FIELDS},
};
use crate::wasm::bytecode::{
    boxing::Primitive, collections::Class as Collection, instant::static_call,
};

pub(super) const FORMAT: &str = "(Ljava/lang/Object;)Ljava/text/AttributedCharacterIterator;";
const GET: &str = "(Ljava/text/AttributedCharacterIterator$Attribute;)Ljava/lang/Object;";
const FIELD: &str = "(Ljava/text/AttributedCharacterIterator$Attribute;)I";
const SET: &str = "(Ljava/util/Set;)I";
const ALL: &str = "()I";
const KEYS: &str = "()Ljava/util/Set;";
const MAP: &str = "()Ljava/util/Map;";
const MASK: u32 = 2;
const VALUE: u32 = 3;
const OUTPUT: u32 = 4;
const LIMIT: u32 = 5;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Format,
    Message,
    Collect,
    Get,
    Keys,
    Map,
    Run(bool, &'static str),
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Format, "formatToCharacterIterator", FORMAT) => Self::Format,
        (DecimalFormat | CompactNumberFormat | SimpleDateFormat, "formatToCharacterIterator", FORMAT) => Self::Collect,
        (MessageFormat, "formatToCharacterIterator", FORMAT) => Self::Message,
        (AttributedIterator, "getAttribute", GET) => Self::Abstract,
        (AttributedIterator, "getAttributes", MAP) => Self::Abstract,
        (AttributedIterator, "getAllAttributeKeys", KEYS) => Self::Abstract,
        (AttributedIterator, "getRunStart" | "getRunLimit", FIELD | SET | ALL) => Self::Abstract,
        (AttributeCursor, "getAttribute", GET) => Self::Get,
        (AttributeCursor, "getAttributes", MAP) => Self::Map,
        (AttributeCursor, "getAllAttributeKeys", KEYS) => Self::Keys,
        (AttributeCursor, "getRunStart" | "getRunLimit", FIELD | SET | ALL) => Self::Run(name=="getRunStart",match descriptor{FIELD=>FIELD,SET=>SET,_=>ALL}),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                return Ok(vec![]);
            }
            Self::Message => return message::format_into(class, true, true, linker, code),
            Self::Collect => {
                let buffer = linker.builtin_instance(Builtin::StringBuffer);
                let init = constructor(class, Builtin::StringBuffer, buffer, "()V", linker)?;
                let collector = linker.builtin_instance(Collector.builtin());
                let format = virtual_call(Format.builtin(), "format", FORMAT_BUFFER, linker)?;
                let text = virtual_call(Builtin::StringBuffer, "toString", STRING, linker)?;
                let length = virtual_call(Builtin::String, "length", "()I", linker)?;
                code.extend([
                    W::StructNewDefault(buffer),
                    W::LocalTee(2),
                    W::Call(init),
                    W::Call(linker.import(Import::FormatRuns)),
                    W::LocalSet(3),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::RefNull(NULL_REF),
                    W::LocalGet(3),
                    W::StructNew(collector),
                    W::Call(format),
                    W::Call(text),
                    W::LocalTee(2),
                    W::I32Const(0),
                    W::LocalGet(2),
                    W::Call(length),
                    W::I32Const(0),
                    W::LocalGet(3),
                    W::StructNew(linker.builtin_instance(AttributeCursor.builtin())),
                ]);
                return Ok(vec![PAYLOAD, EXTERN]);
            }
            Self::Format => {
                let format = virtual_call(Format.builtin(), "format", OBJECT_STRING, linker)?;
                let length = virtual_call(Builtin::String, "length", "()I", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(format),
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    W::Call(length),
                    W::I32Const(0),
                    W::Call(linker.import(Import::FormatRuns)),
                    W::StructNew(linker.builtin_instance(AttributeCursor.builtin())),
                ]);
                return Ok(vec![]);
            }
            _ => {}
        }
        let mut locals = Vec::new();
        if matches!(self, Self::Keys | Self::Map | Self::Run(_, ALL)) {
            locals.push(PAYLOAD);
        }
        locals.extend([ValType::I64, ValType::I32, PAYLOAD, ValType::I32]);
        let mut fields = vec![(MessageField.builtin(), "ARGUMENT")];
        let count = if linker.classes.target_release() < 12 {
            11
        } else {
            FIELDS.len()
        };
        fields.extend(
            FIELDS[..count]
                .iter()
                .map(|&key| (NumberField.builtin(), key)),
        );
        fields.extend(DATE_FIELDS.iter().map(|&key| (DateField.builtin(), key)));
        let mut keys = Vec::new();
        for (i, (owner, name)) in fields.into_iter().enumerate() {
            let field = linker.object_constant(owner, name);
            if i <= 1 || i == count + 1 {
                code.push(W::Call(linker.initialize(field.owner)));
            }
            let bit = if i <= count {
                i
            } else {
                i - count - 1 + DATE_BASE
            };
            keys.push((bit, field.index));
        }
        if matches!(self, Self::Run(_, SET | FIELD) | Self::Get) {
            let contains = if matches!(self, Self::Run(_, SET)) {
                nonnull(1, linker, code);
                Some(virtual_call(
                    Builtin::Collections(Collection::Set),
                    "contains",
                    "(Ljava/lang/Object;)Z",
                    linker,
                )?)
            } else {
                None
            };
            for &(i, key) in &keys {
                code.extend([
                    W::LocalGet(1),
                    W::GlobalGet(key),
                    contains.map_or(W::RefEq, W::Call),
                    W::If(BlockType::Empty),
                    W::LocalGet(MASK),
                    W::I64Const(1 << i),
                    W::I64Or,
                    W::LocalSet(MASK),
                    W::End,
                ]);
            }
        } else {
            code.extend([W::I64Const(-1), W::LocalSet(MASK)]);
        }
        read(class, 0, 4, code);
        code.push(W::RefAsNonNull);
        if matches!(self, Self::Keys) {
            code.push(W::I32Const(-1));
        } else {
            read(class, 0, 3, code);
        }
        read(class, 0, character_iterator::END, code);
        code.extend([
            W::LocalGet(MASK),
            W::Call(linker.import(Import::FormatRange)),
            W::LocalSet(VALUE),
            W::LocalSet(MASK),
            W::LocalSet(LIMIT),
        ]);
        if let Self::Run(start, _) = self {
            if !start {
                code.extend([W::Drop, W::LocalGet(LIMIT)]);
            }
            return Ok(locals);
        }
        code.push(W::Drop);
        let boxed = static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            linker,
        )?;
        if matches!(self, Self::Get) {
            code.extend([
                W::LocalGet(MASK),
                W::I64Eqz,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
                W::LocalGet(MASK),
                W::I64Const(1),
                W::I64Eq,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(VALUE),
                W::Call(boxed),
                W::Else,
                W::LocalGet(1),
                W::End,
                W::End,
            ]);
            return Ok(locals);
        }
        let map = matches!(self, Self::Map);
        let owner = Builtin::Collections(if map {
            Collection::HashMap
        } else {
            Collection::HashSet
        });
        let ty = linker.builtin_instance(owner);
        let init = constructor(class, owner, ty, "()V", linker)?;
        let insert = if map {
            virtual_call(
                owner,
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?
        } else {
            virtual_call(owner, "add", "(Ljava/lang/Object;)Z", linker)?
        };
        code.extend([W::StructNewDefault(ty), W::LocalTee(OUTPUT), W::Call(init)]);
        for (i, key) in keys {
            code.extend([
                W::LocalGet(MASK),
                W::I64Const(1 << i),
                W::I64And,
                W::I64Eqz,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(OUTPUT),
                W::GlobalGet(key),
            ]);
            if map {
                if i == 0 {
                    code.extend([W::LocalGet(VALUE), W::Call(boxed)]);
                } else {
                    code.push(W::GlobalGet(key));
                }
            }
            code.extend([W::Call(insert), W::Drop, W::End]);
        }
        code.push(W::LocalGet(OUTPUT));
        Ok(locals)
    }
}

pub(super) fn collector<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let ty = linker.classes.load_builtin(Collector.builtin());
    code.extend([
        W::LocalGet(3),
        W::RefTestNonNull(HeapType::Concrete(ty)),
        W::If(BlockType::Result(EXTERN)),
    ]);
    read(ty, 3, 4, code);
    code.extend([W::Else, W::RefNull(RefType::EXTERNREF.heap_type), W::End]);
}
