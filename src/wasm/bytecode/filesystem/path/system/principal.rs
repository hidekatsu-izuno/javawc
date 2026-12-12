//! Unix principal values and the default file system's lookup service.
use super::*;
use wasm_encoder::HeapType;

const MISSING_NAME: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
const EQUALS: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Service,
    Lookup(bool),
    Init,
    MissingName,
    Name(Class),
    Hash(Class),
    Equal(Class),
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Service => singleton(
                Singleton::Lookup,
                Builtin::NioPath(WasiLookup),
                linker,
                code,
            ),
            Self::Lookup(group) => return lookup(group, linker, code),
            Self::Init => {
                let class = linker.exception(Builtin::NioPath(PrincipalMissing));
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: MISSING_NAME,
                    },
                ]);
            }
            Self::MissingName => read(
                linker.exception(Builtin::NioPath(PrincipalMissing)),
                0,
                MISSING_NAME,
                code,
            ),
            Self::Name(kind) => read(
                linker.classes.load_builtin(Builtin::NioPath(kind)),
                0,
                0,
                code,
            ),
            Self::Hash(kind) => {
                let class = linker.classes.load_builtin(Builtin::NioPath(kind));
                read(class, 0, 1, code);
                code.extend([
                    W::I32Const(-1),
                    W::I32Eq,
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                read(class, 0, 0, code);
                code.extend([
                    W::Call(virtual_call(Builtin::String, "hashCode", "()I", linker)?),
                    W::Else,
                ]);
                read(class, 0, 1, code);
                code.push(W::End);
            }
            Self::Equal(kind) => {
                let class = linker.classes.load_builtin(Builtin::NioPath(kind));
                // Users and groups occupy separate ID namespaces.
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                read(class, 0, 1, code);
                read(class, 1, 1, code);
                code.extend([
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                read(class, 0, 1, code);
                code.extend([
                    W::I32Const(-1),
                    W::I32Eq,
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                read(class, 0, 0, code);
                read(class, 1, 0, code);
                code.extend([
                    W::Call(virtual_call(Builtin::String, "equals", EQUALS, linker)?),
                    W::Else,
                    W::I32Const(1),
                    W::End,
                ]);
            }
        }
        Ok(Vec::new())
    }
}

fn read(class: u32, local: u32, field_index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn lookup<R: Read + Seek>(
    group: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let kind = Builtin::NioPath(if group { WasiGroup } else { WasiUser });
    let class = linker.builtin_instance(kind);
    if !group {
        let equals = virtual_call(Builtin::String, "equals", EQUALS, linker)?;
        for (name, key) in [
            ("OWNER@", Singleton::Owner),
            ("GROUP@", Singleton::Group),
            ("EVERYONE@", Singleton::Everyone),
        ] {
            let text = concat::word(name, linker);
            let global = linker.filesystem_singleton(key, kind);
            code.extend([
                W::LocalGet(1),
                W::Call(text),
                W::Call(equals),
                W::If(BlockType::Empty),
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(text),
                W::I32Const(-1),
                W::StructNew(class),
                W::GlobalSet(global),
                W::End,
                W::GlobalGet(global),
                W::Return,
                W::End,
            ]);
        }
    }
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let (error, init) = constructor(
        Builtin::NioPath(PrincipalMissing),
        "(Ljava/lang/String;)V",
        linker,
    )?;
    code.extend(standard::text(1, string, chars));
    code.extend([
        W::I32Const(i32::from(group)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::FilePrincipalLookup)),
        W::LocalSet(4),
        W::LocalSet(3),
        W::LocalGet(4),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(error),
        W::LocalTee(2),
        W::LocalGet(3),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Else,
        W::Call(concat::word("", linker)),
        W::End,
        W::Call(init),
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(1),
        W::LocalGet(3),
        W::StructNew(class),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}
