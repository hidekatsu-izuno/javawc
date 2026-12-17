//! Use the JavaBeans introspector so explicit BeanInfo and property
//! naming (including isReady and getURL) follow the same rules as Java.
use super::*;
use crate::wasm::bytecode::beans::Class as Beans;

const PROPERTY: Builtin = Builtin::Beans(Beans::PropertyDescriptor);
const METHOD: &str = "()Ljava/lang/reflect/Method;";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name == "getCommonPropertyType" {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            mirror(Builtin::Object, l),
            W::End,
        ]);
        return Ok(vec![]);
    }
    nonnull(1, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(3),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    if name == "invoke" {
        let locals = invoke::emit(false, class, l, c)?;
        c.extend([W::End, W::RefNull(NULL_REF)]);
        return Ok(locals);
    }
    let write = name == "setValue";
    let list = if write { 5 } else { 4 };
    let prop = list + 1;
    let key = list + 2;
    let index = list + 3;
    let resolved = virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?;
    if name == "isReadOnly" {
        c.extend([W::LocalGet(1), W::I32Const(1), W::Call(resolved)]);
        c.extend(get(class, 0, 0));
        c.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
    }
    c.extend([
        W::LocalGet(3),
        W::Call(virtual_call(
            Builtin::Object,
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(key),
    ]);
    if write {
        c.extend(get(class, 0, 0));
        c.push(W::If(BlockType::Empty));
        reject(true, key, l, c);
        c.push(W::End);
    }
    let props = l.classes.load("[Ljava/beans/PropertyDescriptor;")?;
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(static_call(
            class,
            Builtin::Beans(Beans::Introspector),
            "getBeanInfo",
            "(Ljava/lang/Class;)Ljava/beans/BeanInfo;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Beans(Beans::BeanInfo),
            "getPropertyDescriptors",
            "()[Ljava/beans/PropertyDescriptor;",
            l,
        )?),
        W::LocalSet(list),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(list),
        cast(props),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    reject(false, key, l, c);
    c.extend([
        W::End,
        W::LocalGet(list),
        cast(props),
        W::LocalGet(index),
        W::ArrayGet(props),
        W::LocalSet(prop),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::LocalGet(key),
        W::LocalGet(prop),
        W::Call(virtual_call(
            Builtin::Beans(Beans::FeatureDescriptor),
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(0),
        W::End,
    ]);
    if name == "getType" {
        c.extend([W::LocalGet(1), W::I32Const(1), W::Call(resolved)]);
        c.extend(get(class, 0, 0));
        c.push(W::BrIf(0));
    }
    c.extend([
        W::LocalGet(prop),
        W::Call(virtual_call(
            PROPERTY,
            if name == "getValue" {
                "getReadMethod"
            } else {
                "getWriteMethod"
            },
            METHOD,
            l,
        )?),
        W::LocalTee(list),
        W::RefIsNull,
    ]);
    match name {
        "isReadOnly" => c.push(W::Return),
        "getType" => c.extend([
            W::BrIf(0),
            W::LocalGet(prop),
            W::Call(virtual_call(
                PROPERTY,
                "getPropertyType",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::Return,
        ]),
        "getValue" | "setValue" => {
            c.push(W::If(BlockType::Empty));
            reject(write, key, l, c);
            c.push(W::End);
            exceptions::open_catch(c);
            c.extend([W::LocalGet(list), W::LocalGet(2)]);
            if write {
                c.push(W::LocalGet(4));
            }
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljava/lang/Object;")?,
                    array_size: u32::from(write),
                },
                W::Call(l.invoke_bean_property(class, write)?),
                W::LocalSet(list),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(virtual_call(
                    CONTEXT,
                    "setPropertyResolved",
                    "(Ljava/lang/Object;Ljava/lang/Object;)V",
                    l,
                )?),
            ]);
            if !write {
                c.push(W::LocalGet(list));
            }
            c.push(W::Return);
            exceptions::close_catch(c);
            invocation_failure(list, l, c)?;
        }
        _ => unreachable!(),
    }
    c.push(W::End);
    fallback(name, c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn reject<R: Read + Seek>(write: bool, key: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let ty = if write {
        ElPropertyNotWritableException
    } else {
        ElPropertyNotFoundException
    };
    exceptions::throw_new_with_message(l.exception(Builtin::Servlet(ty)), W::LocalGet(key), c);
}
