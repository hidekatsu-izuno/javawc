//! java.beans.Beans class loading and headless application settings.
use super::*;
use crate::wasm::bytecode::{Value, concat, documents::nonnull, instant::static_call};
use wasm_encoder::BlockType;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Instantiate(bool),
    GetInstance,
    IsInstance,
    Flag(&'static str, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Beans, "<init>", "()V") => Self::Init,
        (Beans, "instantiate", "(Ljava/lang/ClassLoader;Ljava/lang/String;)Ljava/lang/Object;") => Self::Instantiate(false),
        (Beans, "instantiate", "(Ljava/lang/ClassLoader;Ljava/lang/String;Ljava/beans/beancontext/BeanContext;)Ljava/lang/Object;") => Self::Instantiate(true),
        (Beans, "getInstanceOf", "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;") => Self::GetInstance,
        (Beans, "isInstanceOf", "(Ljava/lang/Object;Ljava/lang/Class;)Z") => Self::IsInstance,
        (Beans, "isDesignTime", "()Z") => Self::Flag("java/beans/Beans/designTime", false),
        (Beans, "setDesignTime", "(Z)V") => Self::Flag("java/beans/Beans/designTime", true),
        (Beans, "isGuiAvailable", "()Z") => Self::Flag("java/beans/Beans/guiAvailable", false),
        (Beans, "setGuiAvailable", "(Z)V") => Self::Flag("java/beans/Beans/guiAvailable", true),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {}
            Self::GetInstance => code.push(W::LocalGet(0)),
            Self::IsInstance => {
                nonnull(0, linker, code);
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(Builtin::Class, "isInstance", EQUALS, linker)?),
                ]);
            }
            Self::Flag(key, set) => {
                let global = linker.builtin_global(key, Value::Int);
                if set {
                    code.extend([W::LocalGet(0), W::GlobalSet(global)]);
                } else {
                    code.push(W::GlobalGet(global));
                }
            }
            Self::Instantiate(context) => {
                let bean = if context { 3 } else { 2 };
                let input = bean + 1;
                let loader = Builtin::ClassLoader;
                let stream = Builtin::ObjectInputStream;
                let ty = linker.classes.load_builtin(stream);
                let ctor = linker
                    .construct(
                        class,
                        &reference(stream, "<init>", "(Ljava/io/InputStream;)V"),
                        ty,
                        ty,
                    )?
                    .expect("ObjectInputStream constructor");
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Call(static_call(
                        class,
                        loader,
                        "getSystemClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        linker,
                    )?),
                    W::LocalSet(0),
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(46),
                    W::I32Const(47),
                    W::Call(virtual_call(
                        Builtin::String,
                        "replace",
                        "(CC)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(concat::word(".ser", linker)),
                    W::Call(virtual_call(
                        Builtin::String,
                        "concat",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(virtual_call(
                        loader,
                        "getResourceAsStream",
                        "(Ljava/lang/String;)Ljava/io/InputStream;",
                        linker,
                    )?),
                    W::LocalTee(input),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        Builtin::Class,
                        "forName",
                        "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
                        linker,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "newInstance",
                        GET_OBJECT,
                        linker,
                    )?),
                    W::LocalSet(bean),
                    W::Else,
                    W::StructNewDefault(ty),
                    W::LocalTee(bean),
                    W::LocalGet(input),
                    W::Call(ctor),
                    W::LocalGet(bean),
                    W::Call(virtual_call(stream, "readObject", GET_OBJECT, linker)?),
                    W::LocalGet(bean),
                    W::Call(virtual_call(stream, "close", "()V", linker)?),
                    W::LocalSet(bean),
                    W::End,
                ]);
                if context {
                    let collection =
                        Builtin::Collections(crate::wasm::bytecode::collections::Class::Collection);
                    code.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(2),
                        W::LocalGet(bean),
                        W::Call(virtual_call(collection, "add", EQUALS, linker)?),
                        W::Drop,
                        W::End,
                    ]);
                }
                code.push(W::LocalGet(bean));
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
