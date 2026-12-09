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
use crate::wasm::bytecode::{documents, exceptions::TAG};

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
        linker.enable_runtime_class_definition();
        let (bytes, name, domain) = match self {
            Self::Unnamed => (1, None, None),
            Self::Named => (2, Some(1), None),
            Self::Domain => (2, Some(1), Some(5)),
            Self::Buffer => return buffer(linker, code),
        };
        let first = bytes + 3 + u32::from(domain.is_some());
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
        );
        let byte_array = linker.classes.load("[B")?;
        let chars = linker.classes.load("[C")?;
        let string = linker.runtime_string();
        let class = linker.builtin_instance(Builtin::Class);
        let loader = linker.classes.load_builtin(Builtin::ClassLoader);
        documents::nonnull(bytes, linker, &mut code);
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
            super::optional_chars(name, string, chars, &mut code);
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
                &mut code,
            );
            code.push(W::End);
        }
        code.extend([
            W::LocalGet(text),
            cast(chars),
            W::StructNew(string),
            W::LocalSet(binary),
        ]);
        reject_duplicate(binary, linker, &mut code);

        if linker.classes.target_release() >= 9 {
            let unnamed =
                loader_method(linker, loader, "getUnnamedModule", "()Ljava/lang/Module;")?;
            code.extend([W::LocalGet(0), W::Call(unnamed), W::LocalSet(module)]);
        }
        let hierarchy = DefinitionHierarchy {
            class,
            token,
            binary,
            module,
            flags,
            name: text,
        };
        code.extend([
            W::LocalGet(parent),
            cast(chars),
            W::StructNew(string),
            W::LocalSet(text),
        ]);
        hierarchy.resolve(superclass, false, linker, &mut code)?;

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
        hierarchy.resolve(interface, true, linker, &mut code)?;
        code.extend([
            W::LocalGet(next),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(next),
            W::Br(0),
            W::End,
            W::End,
        ]);
        // Resolving a supertype invokes Java loader code, which can initiate
        // another definition of the same class before this one is published.
        reject_duplicate(binary, linker, &mut code);
        code.push(W::I32Const(0));
        super::loader::package_prefix(binary, next, linker, &mut code)?;
        code.extend([W::LocalGet(binary), W::LocalGet(id), W::LocalGet(module)]);
        code.push(W::LocalGet(flags));
        code.extend([
            W::LocalGet(token),
            W::RefAsNonNull,
            W::Call(linker.import(Import::PreparedClassKind)),
        ]);
        let default_domain = linker.bootstrap_domain();
        if let Some(domain) = domain {
            code.extend([
                W::LocalGet(domain),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(default_domain),
                W::Else,
                W::LocalGet(domain),
                W::End,
            ]);
        } else {
            code.push(W::Call(default_domain));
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
            W::LocalGet(0),
            W::RefNull(NULL_REF),
        ]);
        super::loader::package_name(binary, next, linker, &mut code)?;
        code.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::StructNew(class),
            W::LocalSet(mirror),
            W::LocalGet(token),
            W::RefAsNonNull,
            W::LocalGet(mirror),
            cast(class),
            W::Call(linker.import(Import::PublishDefinedClass)),
            W::LocalGet(0),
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
        code.extend([W::LocalGet(mirror), W::End]);
        Ok(Body::new(
            [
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
            ],
            code,
        ))
    }
}

fn reject_duplicate<R: Read + Seek>(name: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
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

struct DefinitionHierarchy {
    class: u32,
    token: u32,
    binary: u32,
    module: u32,
    flags: u32,
    name: u32,
}

impl DefinitionHierarchy {
    fn resolve<R: Read + Seek>(
        &self,
        result: u32,
        interface: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.extend([
            W::LocalGet(self.binary),
            W::LocalGet(self.name),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
        ]);
        self.throw(Builtin::ClassCircularityError, self.binary, linker, code);

        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        load_named(self.name, 0, result, linker, code)?;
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
            W::I32Const(if interface { i32::from(INTERFACE) } else { 0 }),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        self.throw(
            Builtin::IncompatibleClassChangeError,
            self.name,
            linker,
            code,
        );
        if !interface {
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
            W::LocalGet(0),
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
