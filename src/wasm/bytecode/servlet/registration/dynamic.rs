//! Append dynamic registrations to the same name/value array used by lookups.
use super::super::{deployment, emit::virtual_method};
use super::*;
use crate::wasm::bytecode::{
    documents::{nonnull, nonnull_with, virtual_call},
    exceptions,
};
use wasm_encoder::BlockType;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::servlet) enum Source {
    Name,
    JspFile,
    Class,
    Instance,
}

impl Source {
    pub(super) fn add<R: Read + Seek>(
        self,
        filter: bool,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const OLD: u32 = 3;
        const LEN: u32 = 4;
        const NEXT: u32 = 5;
        const MAP: u32 = 6;
        const ENTRY: u32 = 7;
        let invalid = Builtin::IllegalArgumentException;
        if matches!(self, Self::JspFile) {
            nonnull_with(2, invalid, linker, code);
            code.extend([
                W::LocalGet(2),
                W::Call(word("/", linker)),
                W::Call(virtual_call(
                    Builtin::String,
                    "startsWith",
                    "(Ljava/lang/String;)Z",
                    linker,
                )?),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(linker.exception(invalid)));
            code.push(W::End);
        }
        nonnull_with(1, invalid, linker, code);
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", linker)?),
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(linker.exception(invalid)));
        code.push(W::End);
        context_settings::check_starting(linker, code);
        if !deployment::prepare_components(filter, linker)? {
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalStateException),
            ));
            return Ok(vec![]);
        }
        let array = linker.classes.load("[Ljava/lang/Object;")?;
        let (kind, name, descriptor) = if filter {
            (
                Class::FilterRegistrationImpl,
                "getFilterRegistration",
                "(Ljava/lang/String;)Ljakarta/servlet/FilterRegistration;",
            )
        } else {
            (
                Class::ServletRegistrationImpl,
                "getServletRegistration",
                "(Ljava/lang/String;)Ljakarta/servlet/ServletRegistration;",
            )
        };
        let field = catalogue_field(filter);
        let registration = linker.builtin_instance(Builtin::Servlet(kind));
        let lookup = virtual_method(class, Class::Context, name, descriptor, linker)?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(lookup),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ]);
        nonnull(2, linker, code);
        code.extend(get(class, field, 0));
        code.extend([
            W::LocalTee(OLD),
            cast(array),
            W::ArrayLen,
            W::LocalTee(LEN),
            W::I32Const(2),
            W::I32Add,
            W::ArrayNewDefault(array),
            W::LocalTee(NEXT),
            cast(array),
            W::I32Const(0),
            W::LocalGet(OLD),
            cast(array),
            W::I32Const(0),
            W::LocalGet(LEN),
            W::ArrayCopy {
                array_type_index_dst: array,
                array_type_index_src: array,
            },
        ]);
        let parameters = init_parameters::Map::new(linker)?;
        parameters.allocate(MAP, code);
        if matches!(self, Self::JspFile) {
            // Snapshot the deployment's JSP handler before publishing the new
            // registration. The page path replaces any inherited jspFile.
            let put_all = virtual_call(
                Builtin::Collections(collections::Class::LinkedHashMap),
                "putAll",
                "(Ljava/util/Map;)V",
                linker,
            )?;
            code.extend([
                W::LocalGet(0),
                W::Call(word("jsp", linker)),
                W::Call(lookup),
                W::LocalTee(ENTRY),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(word("org.apache.jasper.servlet.JspServlet", linker)),
                W::LocalSet(OLD),
                W::Else,
                W::LocalGet(MAP),
            ]);
            code.extend(get(registration, PARAMETERS, ENTRY));
            code.push(W::Call(put_all));
            code.extend(get(registration, 2, ENTRY));
            code.extend([
                W::LocalSet(OLD),
                W::End,
                W::LocalGet(MAP),
                W::Call(word("jspFile", linker)),
                W::LocalGet(2),
                W::Call(parameters.put),
                W::Drop,
                W::LocalGet(OLD),
                W::LocalSet(2),
            ]);
        }
        code.extend([W::LocalGet(1), W::LocalGet(MAP), W::LocalGet(2)]);
        if matches!(self, Self::Instance) {
            code.push(W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                linker,
            )?));
        }
        if !matches!(self, Self::Name | Self::JspFile) {
            code.push(W::Call(virtual_call(
                Builtin::Class,
                "getName",
                "()Ljava/lang/String;",
                linker,
            )?));
        }
        code.extend([W::LocalGet(LEN), W::I32Const(1), W::I32ShrU]);
        if !filter {
            code.extend([W::RefNull(NULL_REF), W::I32Const(-1)]);
        }
        code.extend([
            if matches!(self, Self::Instance) {
                W::LocalGet(2)
            } else {
                W::RefNull(NULL_REF)
            },
            W::RefNull(NULL_REF),
        ]);
        if !filter {
            code.push(W::I64Const(0));
        }
        code.extend([
            W::StructNew(registration),
            W::LocalSet(ENTRY),
            W::LocalGet(NEXT),
            cast(array),
            W::LocalGet(LEN),
            W::LocalGet(1),
            W::ArraySet(array),
            W::LocalGet(NEXT),
            cast(array),
            W::LocalGet(LEN),
            W::I32Const(1),
            W::I32Add,
            W::LocalGet(ENTRY),
            W::ArraySet(array),
        ]);
        if !filter {
            let chars = linker.classes.load("[C")?;
            code.extend(get(registration, SERVLET_SLOT, ENTRY));
            code.extend(crate::wasm::bytecode::standard::text(
                1,
                linker.runtime_string(),
                chars,
            ));
            code.push(W::Call(
                linker.import(crate::wasm::archive_runtime::Import::ServletRegister),
            ));
            mappings::check_status(LEN, linker, code);
        }
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(NEXT),
            set(class, field),
            W::LocalGet(ENTRY),
        ]);
        Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD])
    }
}
