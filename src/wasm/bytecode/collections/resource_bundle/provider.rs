//! java.util.spi.AbstractResourceBundleProvider
use super::*;
use crate::java::classfile::VARARGS;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{collections::list, documents::nonnull, link::NULL_REF, standard},
};

const FORMATS: u32 = 0;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Name,
    Get,
}

impl Method {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init(true) => PROTECTED | VARARGS,
            Self::Init(false) | Self::Name => PROTECTED,
            Self::Get => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(explicit) => init(explicit, class, linker, code),
            Self::Name => {
                nonnull(1, linker, code);
                nonnull(2, linker, code);
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                let locale = linker.classes.load_builtin(Builtin::Collections(Locale));
                code.extend(standard::text(1, string, chars));
                code.extend([
                    W::LocalGet(2),
                    cast(locale),
                    W::Call(linker.import(Import::BundleName)),
                    W::StructNew(string),
                ]);
                Ok(vec![])
            }
            Self::Get => lookup(class, linker, code),
        }
    }
}

// Copy the caller's array into a sequence of format tags. A one selects
// properties, a zero selects a class. Preserve order, including duplicates.
fn init<R: Read + Seek>(
    explicit: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let tags = linker.classes.load("[I")?;
    if !explicit {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::I32Const(1),
            W::ArrayNewFixed {
                array_type_index: tags,
                array_size: 1,
            },
            set(class, FORMATS),
        ]);
        return Ok(vec![]);
    }
    const COPY: u32 = 2;
    const INDEX: u32 = 3;
    const ITEM: u32 = 4;
    nonnull(1, linker, code);
    let array = list::arrays(linker)?;
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    let equals = linker.string_equals();
    code.extend([
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        invalid,
        W::Call(concat::word("empty formats", linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::ArrayNewDefault(tags),
        W::LocalSet(COPY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COPY),
        cast(tags),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ITEM),
        W::Call(concat::word("java.properties", linker)),
        W::LocalGet(ITEM),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::LocalGet(COPY),
        cast(tags),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::ArraySet(tags),
        W::Else,
        W::Call(concat::word("java.class", linker)),
        W::LocalGet(ITEM),
        W::Call(equals),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(invalid, W::LocalGet(ITEM), code);
    code.extend([
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(COPY),
        set(class, FORMATS),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn lookup<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MODULE: u32 = 3;
    const NAME: u32 = 4;
    const INDEX: u32 = 5;
    const TAG: u32 = 6;
    let tags = linker.classes.load("[I")?;
    let provider = Builtin::Collections(AbstractBundleProvider);
    let module = Builtin::Language(crate::wasm::bytecode::language::Class::Module);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getModule",
            "()Ljava/lang/Module;",
            linker,
        )?),
        W::LocalSet(MODULE),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(
            linker
                .virtual_call(
                    class,
                    &MethodRef {
                        class: provider.name().into(),
                        name: "toBundleName".into(),
                        descriptor: "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;"
                            .into(),
                    },
                    false,
                )?
                .0,
        ),
        W::LocalSet(NAME),
    ]);
    nonnull(NAME, linker, code);
    let aliases = linker.classes.target_release() >= 17;
    if aliases {
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(INDEX),
        ]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    code.extend(get(class, FORMATS, 0));
    code.extend([cast(tags), W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    code.extend(get(class, FORMATS, 0));
    code.extend([
        cast(tags),
        W::LocalGet(INDEX),
        W::ArrayGet(tags),
        W::LocalSet(TAG),
    ]);
    for (name, source, owner) in linker.provider_bundles()? {
        if name.contains("://") {
            continue;
        }
        let properties = matches!(source, load::Source::Properties(_));
        code.extend([
            W::LocalGet(TAG),
            W::I32Const(i32::from(properties)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(NAME),
            W::Call(concat::word(&name, linker)),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
            W::LocalGet(MODULE),
        ]);
        if let Some(owner) = owner {
            code.extend([W::Call(linker.boot_module(&owner)), W::RefEq]);
        } else {
            code.extend([
                W::Call(virtual_call(module, "isNamed", "()Z", linker)?),
                W::I32Eqz,
            ]);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::Call(linker.bundle_factory(source)),
            W::Return,
            W::End,
            W::End,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if aliases {
        retry_alternate(NAME, 7, linker, code)?;
    }
    code.push(W::RefNull(NULL_REF));
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

// Both provider and Control methods take base name and locale in slots 1
// and 2. Their lookup loops retry at different levels of the format search.
pub(super) fn retry_alternate<R: Read + Seek>(
    name: u32,
    retried: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let locale = linker.classes.load_builtin(Builtin::Collections(Locale));
    code.extend([
        W::LocalGet(retried),
        W::BrIf(1),
        W::I32Const(1),
        W::LocalSet(retried),
    ]);
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    code.extend(standard::text(1, string, chars));
    code.extend(standard::text(name, string, chars));
    code.extend([
        W::LocalGet(2),
        cast(locale),
        W::Call(linker.import(Import::AlternateBundleName)),
        W::BrOnNull(1),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(name),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
