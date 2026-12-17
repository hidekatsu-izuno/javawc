//! java.beans.Beans class loading and headless application settings.
use super::*;
use crate::wasm::bytecode::{Value, concat, documents::nonnull, exceptions, instant::static_call};
use wasm_encoder::BlockType;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Instantiate(u32),
    GetInstance,
    IsInstance,
    Flag(&'static str, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Beans, "<init>", "()V") => Self::Init,
        (Beans, "instantiate", "(Ljava/lang/ClassLoader;Ljava/lang/String;)Ljava/lang/Object;") => Self::Instantiate(2),
        (Beans, "instantiate", "(Ljava/lang/ClassLoader;Ljava/lang/String;Ljava/beans/beancontext/BeanContext;)Ljava/lang/Object;") => Self::Instantiate(3),
        (Beans, "instantiate", "(Ljava/lang/ClassLoader;Ljava/lang/String;Ljava/beans/beancontext/BeanContext;Ljava/beans/AppletInitializer;)Ljava/lang/Object;") => Self::Instantiate(4),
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
            Self::Instantiate(bean) => {
                let input = bean + 1;
                let loader = Builtin::ClassLoader;
                let wrapper = input + 1;
                let read_failure = wrapper + 1;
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
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                deserialize(class, bean, input, wrapper, read_failure, linker, code)?;
                code.push(W::End);
                // A serialized null also falls back to reflective construction.
                code.extend([W::LocalGet(bean), W::RefIsNull, W::If(BlockType::Empty)]);
                instantiate_class(class, bean, input, read_failure, linker, code)?;
                let fresh = read_failure + 1;
                let is_applet = fresh + 1;
                let initializer = Builtin::Beans(AppletInitializer);
                let applet = Builtin::Beans(Applet);
                code.extend([
                    W::I32Const(1),
                    W::LocalSet(fresh),
                    W::End,
                    W::LocalGet(bean),
                    W::RefTestNonNull(HeapType::Concrete(linker.classes.load_builtin(applet))),
                    W::LocalSet(is_applet),
                ]);
                if bean == 4 {
                    code.extend([
                        W::LocalGet(is_applet),
                        W::LocalGet(3),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::I32And,
                        W::If(BlockType::Empty),
                        W::LocalGet(3),
                        W::LocalGet(bean),
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            initializer,
                            "initialize",
                            applet::INITIALIZE,
                            linker,
                        )?),
                        W::End,
                    ]);
                }
                if bean >= 3 {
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
                // Serialized applets have already been initialized.
                code.extend([
                    W::LocalGet(is_applet),
                    W::If(BlockType::Empty),
                    W::LocalGet(fresh),
                    W::If(BlockType::Empty),
                    W::LocalGet(bean),
                    W::Call(virtual_call(applet, "init", "()V", linker)?),
                    W::End,
                ]);
                if bean == 4 {
                    code.extend([
                        W::LocalGet(3),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(3),
                        W::LocalGet(bean),
                        W::Call(virtual_call(
                            initializer,
                            "activate",
                            applet::ACTIVATE,
                            linker,
                        )?),
                        W::End,
                    ]);
                }
                code.extend([W::End, W::LocalGet(bean)]);
                return Ok(vec![
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                ]);
            }
        }
        Ok(vec![])
    }
}

// The raw resource belongs to Beans, including when reading the object
// stream header fails before its constructor can return.
fn deserialize<R: Read + Seek>(
    caller: u32,
    bean: u32,
    input: u32,
    wrapper: u32,
    failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let stream = Builtin::ObjectInputStream;
    let ty = linker.classes.load_builtin(stream);
    let ctor = linker
        .construct(
            caller,
            &reference(stream, "<init>", "(Ljava/io/InputStream;)V"),
            ty,
            ty,
        )?
        .expect("ObjectInputStream constructor");

    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::StructNewDefault(ty),
        W::LocalTee(wrapper),
        W::LocalGet(input),
        W::Call(ctor),
        W::LocalGet(wrapper),
        W::Call(virtual_call(stream, "readObject", GET_OBJECT, linker)?),
        W::LocalSet(bean),
        W::LocalGet(wrapper),
        W::Call(virtual_call(stream, "close", "()V", linker)?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(failure), W::End]);

    // Preserve a primary exception if closing the resource also fails.
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(input),
        W::Call(virtual_call(Builtin::InputStream, "close", "()V", linker)?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(wrapper),
        W::LocalGet(failure),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(wrapper),
        W::LocalSet(failure),
        W::Else,
        W::LocalGet(failure),
        W::LocalGet(wrapper),
        W::Call(virtual_call(
            Builtin::Throwable,
            "addSuppressed",
            "(Ljava/lang/Throwable;)V",
            linker,
        )?),
        W::End,
        W::End,
        // Only IOException allows a second attempt via class lookup.
        W::LocalGet(failure),
        W::RefTestNullable(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::IOException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

// Reuse the stream slot for the exception once deserialization has finished.
fn instantiate_class<R: Read + Seek>(
    caller: u32,
    bean: u32,
    failure: u32,
    read_failure: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let missing = linker.exception(Builtin::ClassNotFoundException);
    let display = virtual_call(Builtin::Object, "toString", GET_STRING, linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(0),
        W::Call(static_call(
            caller,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            linker,
        )?),
        W::LocalSet(bean),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    // Prefer the earlier I/O failure only for a missing class. Access and
    // constructor failures below have their own exception semantics.
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(missing)),
        W::LocalGet(read_failure),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(read_failure),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(bean),
        W::Call(virtual_call(Builtin::Class, "getModifiers", "()I", linker)?),
        W::I32Const(i32::from(PUBLIC)),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        missing,
        [
            W::LocalGet(bean),
            W::Call(display),
            W::Call(concat::word(" : no public access", linker)),
            W::Call(linker.concatenate_strings(2)),
        ],
        code,
    );
    code.extend([W::End, W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(bean),
        W::Call(virtual_call(
            Builtin::Class,
            "newInstance",
            GET_OBJECT,
            linker,
        )?),
        W::LocalSet(bean),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    // Beans.instantiate translates constructor exceptions but propagates Errors.
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(Builtin::Exception),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(bean),
        W::Call(display),
        W::Call(concat::word(" : ", linker)),
        W::LocalGet(failure),
        W::Call(display),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(bean),
    ]);
    code.extend(exceptions::new_throwable(
        missing,
        W::LocalGet(failure),
        W::LocalGet(bean),
        true,
    ));
    code.extend([W::Throw(exceptions::TAG), W::End]);
    Ok(())
}
