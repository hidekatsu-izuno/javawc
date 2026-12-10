//! Guest side of runtime class definition.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{FINAL, INTERFACE, MethodRef, PUBLIC},
    wasm::{archive_runtime::Import, dynamic_class},
};

use super::{
    Body, Builtin, Linker, NULL_REF, PAYLOAD,
    class_type::{CLASS_KIND, FLAGS, SEALED},
    exceptions, loader_method,
    lookup::{MODULE, load_named},
};
use crate::wasm::bytecode::{documents, exceptions::TAG, threads};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Overload {
    Unnamed,
    Named,
    Domain,
    Buffer,
}

impl Overload {
    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let (bytes, name, domain) = match self {
            Self::Unnamed => (1, None, None),
            Self::Named => (2, Some(1), None),
            Self::Domain => (2, Some(1), Some(5)),
            Self::Buffer => return buffer(linker, code),
        };
        let first = bytes + 3 + u32::from(domain.is_some());
        let locals = DefinitionInput {
            loader: 0,
            bytes,
            name,
            domain,
            anchor: None,
            first,
        }
        .emit(linker, &mut code)?;
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// The anchor Class is on the operand stack. The byte array is argument 1.
pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 3;
    const LOADER: u32 = 4;
    const ANCHOR: u32 = 5;
    const DOMAIN: u32 = 6;
    let bytes = linker.classes.load("[B")?;
    let get_loader = documents::virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let get_domain = documents::virtual_call(
        Builtin::Class,
        "getProtectionDomain",
        "()Ljava/security/ProtectionDomain;",
        linker,
    )?;
    code.push(W::LocalSet(ANCHOR));
    documents::nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(LENGTH),
    ]);
    code.extend([
        W::LocalGet(ANCHOR),
        W::Call(get_loader),
        W::LocalTee(LOADER),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let message = super::super::concat::word("Lookup.defineClass for the bootstrap loader", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        W::Call(message),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(ANCHOR),
        W::Call(get_domain),
        W::LocalSet(DOMAIN),
    ]);
    let mut locals = vec![ValType::I32, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD];
    locals.extend(
        DefinitionInput {
            loader: LOADER,
            bytes: 1,
            name: None,
            domain: Some(DOMAIN),
            anchor: Some(ANCHOR),
            first: 7,
        }
        .emit(linker, code)?,
    );
    Ok(locals)
}

struct DefinitionInput {
    loader: u32,
    bytes: u32,
    name: Option<u32>,
    domain: Option<u32>,
    anchor: Option<u32>,
    first: u32,
}

fn loader_domain<R: Read + Seek>(
    receiver: u32,
    cached: u32,
    loader: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    use crate::wasm::bytecode::security_domain::Class as Security;

    let source = linker.builtin_instance(Security::CodeSource.builtin());
    let domain = linker.builtin_instance(Security::ProtectionDomain.builtin());
    documents::field(loader, super::LOADER_DOMAIN, receiver, code);
    code.extend([
        W::LocalTee(cached),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(receiver),
        cast(loader),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(source),
        W::LocalGet(receiver),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(domain),
        W::LocalTee(cached),
        W::StructSet {
            struct_type_index: loader,
            field_index: super::LOADER_DOMAIN,
        },
        W::End,
        W::LocalGet(cached),
    ]);
}

impl DefinitionInput {
    fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        linker.enable_runtime_class_definition();
        let Self {
            loader: receiver,
            bytes,
            name,
            domain,
            anchor,
            first,
        } = self;
        let (
            size,
            token,
            error,
            id,
            text,
            parent,
            flags,
            binary,
            superclass,
            mirror,
            next,
            module,
            interface,
            thread,
        ) = (
            first,
            first + 1,
            first + 2,
            first + 3,
            first + 4,
            first + 5,
            first + 6,
            first + 7,
            first + 8,
            first + 9,
            first + 10,
            first + 11,
            first + 12,
            first + 13,
        );
        let byte_array = linker.classes.load("[B")?;
        let chars = linker.classes.load("[C")?;
        let string = linker.runtime_string();
        let class = linker.builtin_instance(Builtin::Class);
        let loader = linker.classes.load_builtin(Builtin::ClassLoader);
        documents::nonnull(bytes, linker, code);
        code.extend([
            W::LocalGet(bytes),
            cast(byte_array),
            W::ArrayLen,
            W::LocalTee(size),
            W::LocalGet(bytes + 1),
            W::I32LtU,
            W::LocalGet(bytes + 2),
            W::LocalGet(size),
            W::LocalGet(bytes + 1),
            W::I32Sub,
            W::I32GtU,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IndexOutOfBoundsException),
        ));
        code.push(W::End);
        if let Some(name) = name {
            super::optional_chars(name, string, chars, code);
        } else {
            code.push(W::RefNull(HeapType::Concrete(chars)));
        }
        code.extend([
            W::LocalGet(bytes),
            cast(byte_array),
            W::LocalGet(bytes + 1),
            W::LocalGet(bytes + 2),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::I32Const(i32::from(linker.classes.preview_enabled())),
            W::I32Const(i32::from(linker.classes.servlet_namespace_remapped())),
            W::Call(linker.import(Import::PrepareDefinedClass)),
            W::LocalSet(flags),
            W::LocalSet(parent),
            W::LocalSet(text),
            W::LocalSet(id),
            W::LocalSet(error),
            W::LocalSet(token),
        ]);
        for (status, exception) in [
            (dynamic_class::FORMAT, Builtin::ClassFormatError),
            (
                dynamic_class::VERSION,
                Builtin::UnsupportedClassVersionError,
            ),
            (dynamic_class::WRONG_NAME, Builtin::NoClassDefFoundError),
            (dynamic_class::PROHIBITED, Builtin::SecurityException),
        ] {
            code.extend([
                W::LocalGet(error),
                W::I32Const(status),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(text),
                cast(chars),
                W::StructNew(string),
                W::LocalSet(binary),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(exception),
                W::LocalGet(binary),
                code,
            );
            code.push(W::End);
        }
        code.extend([
            W::LocalGet(text),
            cast(chars),
            W::StructNew(string),
            W::LocalSet(binary),
        ]);
        if let Some(anchor) = anchor {
            validate_lookup_package(anchor, token, binary, linker, code)?;
        }
        reject_duplicate(receiver, binary, linker, code);

        if linker.classes.target_release() >= 9 {
            if let Some(anchor) = anchor {
                let get_module = documents::virtual_call(
                    Builtin::Class,
                    "getModule",
                    "()Ljava/lang/Module;",
                    linker,
                )?;
                code.extend([W::LocalGet(anchor), W::Call(get_module)]);
            } else {
                let unnamed =
                    loader_method(linker, loader, "getUnnamedModule", "()Ljava/lang/Module;")?;
                code.extend([W::LocalGet(receiver), W::Call(unnamed)]);
            }
            code.push(W::LocalSet(module));
        }
        let thread_class = linker.builtin_instance(Builtin::Thread);
        code.extend([
            W::Call(linker.current_thread()),
            cast(thread_class),
            W::StructGet {
                struct_type_index: thread_class,
                field_index: threads::ID,
            },
            W::LocalSet(thread),
            W::LocalGet(token),
            W::RefAsNonNull,
            W::LocalGet(receiver),
            cast(loader),
            W::LocalGet(thread),
            W::LocalGet(text),
            cast(chars),
            W::Call(linker.import(Import::BeginDefinedClass)),
        ]);
        reject_definition(text, chars, Builtin::ClassCircularityError, linker, code);

        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        let hierarchy = DefinitionHierarchy {
            class,
            receiver,
            loader,
            token,
            binary,
            module,
            flags,
            name: text,
            thread,
            chars,
            template: parent,
        };
        code.extend([
            W::LocalGet(parent),
            cast(chars),
            W::StructNew(string),
            W::LocalSet(text),
        ]);
        hierarchy.resolve(superclass, None, linker, code)?;

        code.extend([
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::LocalSet(parent),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(token),
            W::RefAsNonNull,
            W::LocalGet(next),
            W::LocalGet(parent),
            cast(chars),
            W::Call(linker.import(Import::PreparedClassInterface)),
            W::LocalTee(text),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(text),
            cast(chars),
            W::StructNew(string),
            W::LocalSet(text),
        ]);
        hierarchy.resolve(interface, Some(next), linker, code)?;
        code.extend([
            W::LocalGet(next),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(next),
            W::Br(0),
            W::End,
            W::End,
            W::Br(2),
        ]);
        exceptions::close_catch(code);
        let finish = [
            W::LocalGet(token),
            W::RefAsNonNull,
            W::Call(linker.import(Import::EndDefinedClass)),
        ];
        code.extend(finish.clone());
        code.extend([W::Throw(TAG), W::End]);
        code.extend(finish);
        // Resolving a supertype invokes Java loader code, which can initiate
        // another definition of the same class before this one is published.
        reject_duplicate(receiver, binary, linker, code);
        code.extend([
            W::LocalGet(token),
            W::RefAsNonNull,
            W::LocalGet(receiver),
            cast(loader),
            W::LocalGet(superclass),
            cast(class),
            W::Call(linker.linked_final_methods()),
            cast(byte_array),
            W::LocalGet(parent),
            cast(chars),
            W::Call(linker.import(Import::VerifyDefinedOverrides)),
        ]);
        reject_definition(
            text,
            chars,
            if linker.classes.target_release() < 17 {
                Builtin::VerifyError
            } else {
                Builtin::IncompatibleClassChangeError
            },
            linker,
            code,
        );
        code.push(W::I32Const(0));
        super::loader::package_prefix(binary, next, linker, code)?;
        code.extend([W::LocalGet(binary), W::LocalGet(id), W::LocalGet(module)]);
        code.push(W::LocalGet(flags));
        code.extend([
            W::LocalGet(token),
            W::RefAsNonNull,
            W::Call(linker.import(Import::PreparedClassKind)),
        ]);
        if let Some(domain) = domain {
            code.extend([
                W::LocalGet(domain),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            loader_domain(receiver, mirror, loader, linker, code);
            code.extend([W::Else, W::LocalGet(domain), W::End]);
        } else {
            loader_domain(receiver, mirror, loader, linker, code);
        }
        code.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::I32Const(0),
            W::LocalGet(flags),
            W::I32Const(i32::from(INTERFACE)),
            W::I32And,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(superclass),
            W::End,
            W::LocalGet(receiver),
            W::RefNull(NULL_REF),
        ]);
        super::loader::package_name(binary, next, linker, code)?;
        code.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::LocalGet(token),
            W::RefAsNonNull,
            W::Call(linker.import(Import::PreparedClassModifiers)),
        ]);
        if anchor.is_some() {
            super::class_type::clear_signers(code);
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.extend([
            W::StructNew(class),
            W::LocalSet(mirror),
            W::LocalGet(token),
            W::RefAsNonNull,
            W::LocalGet(mirror),
            cast(class),
            W::Call(linker.import(Import::PublishDefinedClass)),
            W::LocalGet(receiver),
            W::LocalGet(binary),
            W::LocalGet(mirror),
            W::Call(linker.record_class_initiation()),
        ]);
        if linker.classes.target_release() >= 9 {
            code.extend([
                W::LocalGet(mirror),
                W::Call(linker.defined_class_package()),
                W::Drop,
            ]);
        }
        code.push(W::LocalGet(mirror));
        Ok(vec![
            ValType::I32,
            ValType::Ref(RefType::EXTERNREF),
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            ValType::I64,
        ])
    }
}

fn validate_lookup_package<R: Read + Seek>(
    anchor: u32,
    token: u32,
    binary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(Builtin::Class);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([W::LocalGet(token), W::RefAsNonNull]);
    documents::field(class, super::lookup::NAME, anchor, code);
    code.extend(super::standard::backing(string, chars));
    code.extend([
        W::Call(linker.import(Import::PreparedClassSamePackage)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let release = linker.classes.target_release();
    if release < 17 {
        code.push(W::Call(super::super::concat::word(
            "Class not in same package as lookup class",
            linker,
        )));
    } else {
        code.push(W::LocalGet(binary));
        if release >= 21 {
            let replace = documents::virtual_call(
                Builtin::String,
                "replace",
                "(CC)Ljava/lang/String;",
                linker,
            )?;
            code.extend([
                W::I32Const(i32::from(b'.')),
                W::I32Const(i32::from(b'/')),
                W::Call(replace),
            ]);
        }
        code.extend([
            W::Call(super::super::concat::word(
                " not in same package as lookup class",
                linker,
            )),
            W::Call(linker.concatenate_strings(2)),
        ]);
    }
    code.push(W::LocalSet(anchor));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(anchor),
        code,
    );
    code.push(W::End);
    documents::field(class, super::lookup::NAME, anchor, code);
    code.extend([
        W::LocalGet(binary),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::LinkageError),
        W::LocalGet(binary),
        code,
    );
    code.push(W::End);
    Ok(())
}

fn reject_duplicate<R: Read + Seek>(
    loader: u32,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(loader),
        W::LocalGet(name),
        W::Call(linker.find_loaded_class()),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::LinkageError),
        W::LocalGet(name),
        code,
    );
    code.push(W::End);
}

fn reject_definition<R: Read + Seek>(
    detail: u32,
    chars: u32,
    kind: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let string = linker.runtime_string();
    code.extend([
        W::LocalTee(detail),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(detail),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(detail),
    ]);
    exceptions::throw_new_with_message(linker.exception(kind), W::LocalGet(detail), code);
    code.push(W::End);
}

struct DefinitionHierarchy {
    class: u32,
    receiver: u32,
    loader: u32,
    token: u32,
    binary: u32,
    module: u32,
    flags: u32,
    name: u32,
    thread: u32,
    chars: u32,
    template: u32,
}

impl DefinitionHierarchy {
    fn resolve<R: Read + Seek>(
        &self,
        result: u32,
        index: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.extend([
            W::LocalGet(self.token),
            W::RefAsNonNull,
            index.map_or(W::I32Const(-1), W::LocalGet),
            W::LocalGet(self.receiver),
            cast(self.loader),
            W::LocalGet(self.thread),
            W::LocalGet(self.template),
            cast(self.chars),
            W::Call(linker.import(Import::CheckDefinedSupertype)),
        ]);
        reject_definition(
            result,
            self.chars,
            Builtin::ClassCircularityError,
            linker,
            code,
        );

        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        load_named(self.name, self.receiver, result, linker, code)?;
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.push(W::LocalSet(result));
        let missing = linker.exception(Builtin::ClassNotFoundException);
        code.extend([
            W::LocalGet(result),
            W::RefTestNonNull(HeapType::Concrete(missing)),
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::NoClassDefFoundError),
            W::LocalGet(result),
            W::LocalGet(self.name),
            true,
        ));
        code.extend([
            W::Throw(TAG),
            W::End,
            W::LocalGet(result),
            W::Throw(TAG),
            W::End,
        ]);

        documents::field(self.class, FLAGS, result, code);
        code.extend([
            W::I32Const(i32::from(PUBLIC)),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        self.same_package(result, linker, code)?;
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        self.throw(Builtin::IllegalAccessError, self.name, linker, code);
        code.push(W::End);

        documents::field(self.class, FLAGS, result, code);
        code.extend([
            W::I32Const(i32::from(INTERFACE)),
            W::I32And,
            W::I32Const(index.map_or(0, |_| i32::from(INTERFACE))),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        self.throw(
            Builtin::IncompatibleClassChangeError,
            self.name,
            linker,
            code,
        );
        if index.is_none() {
            documents::field(self.class, FLAGS, result, code);
            code.extend([
                W::I32Const(i32::from(FINAL)),
                W::I32And,
                W::If(BlockType::Empty),
            ]);
            // Java 8 and 11 report final-superclass failures in verification.
            let error = if linker.classes.target_release() < 17 {
                Builtin::VerifyError
            } else {
                Builtin::IncompatibleClassChangeError
            };
            self.throw(error, self.name, linker, code);
        }

        if linker.classes.target_release() >= 17 {
            documents::field(self.class, CLASS_KIND, result, code);
            code.extend([W::I32Const(SEALED), W::I32And, W::If(BlockType::Empty)]);
            documents::field(self.class, MODULE, result, code);
            code.extend([
                W::LocalGet(self.module),
                W::RefEq,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            self.throw(
                Builtin::IncompatibleClassChangeError,
                self.binary,
                linker,
                code,
            );
            code.extend([
                W::LocalGet(self.flags),
                W::I32Const(i32::from(PUBLIC)),
                W::I32And,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            self.same_package(result, linker, code)?;
            code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            self.throw(
                Builtin::IncompatibleClassChangeError,
                self.binary,
                linker,
                code,
            );
            code.push(W::End);
            code.extend([
                W::LocalGet(result),
                W::RefAsNonNull,
                W::LocalGet(self.binary),
                W::RefAsNonNull,
                W::Call(linker.sealed_subtype_allowed()),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            self.throw(
                Builtin::IncompatibleClassChangeError,
                self.binary,
                linker,
                code,
            );
            code.push(W::End);
        }
        Ok(())
    }

    fn same_package<R: Read + Seek>(
        &self,
        result: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let loader = documents::virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            linker,
        )?;
        let string = linker.runtime_string();
        let chars = linker.classes.load("[C")?;
        code.extend([
            W::LocalGet(result),
            W::Call(loader),
            W::LocalGet(self.receiver),
            W::RefEq,
        ]);
        code.extend([W::LocalGet(self.token), W::RefAsNonNull]);
        documents::field(string, 0, self.name, code);
        code.extend([
            cast(chars),
            W::Call(linker.import(Import::PreparedClassSamePackage)),
            W::I32And,
        ]);
        Ok(())
    }

    fn throw<R: Read + Seek>(
        &self,
        kind: Builtin,
        message: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        exceptions::throw_new_with_message(linker.exception(kind), W::LocalGet(message), code);
        code.push(W::End);
    }
}

fn buffer<R: Read + Seek>(linker: &mut Linker<R>, mut code: Vec<W<'static>>) -> Result<Body> {
    const BUFFER: u32 = 2;
    const DOMAIN: u32 = 3;
    const LENGTH: u32 = 4;
    const COPY: u32 = 5;
    const BYTE_BUFFER: &str = "java/nio/ByteBuffer";
    let loader = linker.classes.load_builtin(Builtin::ClassLoader);
    let call = |linker: &mut Linker<R>, class: &str, name: &str, descriptor: &str| {
        linker
            .virtual_call(
                loader,
                &MethodRef {
                    class: class.into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                },
                false,
            )
            .map(|(function, _)| W::Call(function))
    };
    let define = loader_method(
        linker,
        loader,
        "defineClass",
        "(Ljava/lang/String;[BIILjava/security/ProtectionDomain;)Ljava/lang/Class;",
    )?;
    let bytes = linker.classes.load("[B")?;
    documents::nonnull(BUFFER, linker, &mut code);
    code.extend([
        W::LocalGet(BUFFER),
        call(linker, "java/nio/Buffer", "remaining", "()I")?,
        W::LocalSet(LENGTH),
        W::LocalGet(BUFFER),
        call(linker, BYTE_BUFFER, "hasArray", "()Z")?,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(BUFFER),
        call(linker, BYTE_BUFFER, "array", "()[B")?,
        W::LocalGet(BUFFER),
        call(linker, "java/nio/Buffer", "position", "()I")?,
        W::LocalGet(BUFFER),
        call(linker, BYTE_BUFFER, "arrayOffset", "()I")?,
        W::I32Add,
        W::LocalGet(LENGTH),
        W::LocalGet(DOMAIN),
        W::Call(define),
        W::Return,
        W::End,
        W::LocalGet(LENGTH),
        W::ArrayNewDefault(bytes),
        W::LocalSet(COPY),
        W::LocalGet(BUFFER),
        call(linker, BYTE_BUFFER, "isDirect", "()Z")?,
        W::If(BlockType::Empty),
        W::LocalGet(BUFFER),
        call(linker, BYTE_BUFFER, "duplicate", "()Ljava/nio/ByteBuffer;")?,
        W::LocalSet(BUFFER),
        W::End,
        W::LocalGet(BUFFER),
        W::LocalGet(COPY),
        call(linker, BYTE_BUFFER, "get", "([B)Ljava/nio/ByteBuffer;")?,
        W::Drop,
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(COPY),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::LocalGet(DOMAIN),
        W::Call(define),
        W::End,
    ]);
    Ok(Body::new([ValType::I32, PAYLOAD], code))
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}
