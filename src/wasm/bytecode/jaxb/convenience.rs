//! Static JAXB entry points share the context, adapter and StAX paths.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    collections,
    concat::word,
    documents::{Class as D, nonnull},
    instant::static_call,
};

pub(super) const INPUT: &str = "(Ljava/io/InputStream;Ljava/lang/Class;)Ljava/lang/Object;";
pub(super) const READER: &str = "(Ljava/io/Reader;Ljava/lang/Class;)Ljava/lang/Object;";
pub(super) const SOURCE: &str = "(Ljavax/xml/transform/Source;Ljava/lang/Class;)Ljava/lang/Object;";
const TYPED: &str = "(Ljavax/xml/transform/Source;Ljava/lang/Class;)Ljakarta/xml/bind/JAXBElement;";
const EMPTY: BlockType = BlockType::Empty;
const KIND: u32 = 2;
const TMP: u32 = 3;
const WRAPPER: u32 = 4;
use crate::wasm::bytecode::Code;

runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (JaxbFacade,"unmarshal",INPUT|READER|SOURCE)=>Op::Facade,
    (JaxbFacade,"marshal","(Ljava/lang/Object;Ljava/io/Writer;)V"|
        "(Ljava/lang/Object;Ljava/io/OutputStream;)V"|
        "(Ljava/lang/Object;Ljavax/xml/transform/Result;)V")=>Op::Facade,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let writing = m.name == "marshal";
    exceptions::open_catch(c);
    if writing {
        nonnull(0, l, c);
        nonnull_with(1, Builtin::IllegalArgumentException, l, c);
        select_root(class, l, c)?;
    } else {
        nonnull_with(0, Builtin::IllegalArgumentException, l, c);
        c.extend([W::LocalGet(1), W::LocalSet(KIND)]);
    }
    let array = l.classes.load("[Ljava/lang/Class;")?;
    c.extend([
        W::LocalGet(KIND),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 1,
        },
        W::Call(static_call(
            class,
            J(JAXBContext),
            "newInstance",
            "([Ljava/lang/Class;)Ljakarta/xml/bind/JAXBContext;",
            l,
        )?),
    ]);
    if writing {
        c.extend([
            W::Call(virtual_call(
                J(JAXBContext),
                "createMarshaller",
                "()Ljakarta/xml/bind/Marshaller;",
                l,
            )?),
            W::LocalTee(TMP),
            W::Call(word("jaxb.formatted.output", l)),
            W::I32Const(1),
            W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Boolean),
                "valueOf",
                "(Z)Ljava/lang/Boolean;",
                l,
            )?),
            W::Call(virtual_call(
                J(Marshaller),
                "setProperty",
                "(Ljava/lang/String;Ljava/lang/Object;)V",
                l,
            )?),
            W::LocalGet(TMP),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(J(Marshaller), "marshal", &m.descriptor, l)?),
            W::Return,
        ]);
    } else {
        c.push(W::Call(virtual_call(
            J(JAXBContext),
            "createUnmarshaller",
            "()Ljakarta/xml/bind/Unmarshaller;",
            l,
        )?));
        if m.descriptor == SOURCE {
            c.push(W::LocalGet(0));
        } else {
            let desc = if m.descriptor == INPUT {
                "(Ljava/io/InputStream;)V"
            } else {
                "(Ljava/io/Reader;)V"
            };
            let (ty, init) =
                collections::constructor(class, Builtin::Document(D::StreamSource), desc, l)?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(TMP),
                W::LocalGet(0),
                W::Call(init),
                W::LocalGet(TMP),
            ]);
        }
        c.extend([
            W::LocalGet(KIND),
            W::Call(virtual_call(J(Unmarshaller), "unmarshal", TYPED, l)?),
            W::Call(virtual_call(J(JAXBElement), "getValue", OBJ, l)?),
            W::Return,
        ]);
    }
    exceptions::close_catch(c);
    c.push(W::LocalSet(TMP));
    for error in [J(JAXBException), Builtin::IOException] {
        c.push(W::LocalGet(TMP));
        let id = l.classes.load_builtin(error);
        l.type_test(id, c);
    }
    let (ty, init) = collections::constructor(
        class,
        J(DataBindingException),
        "(Ljava/lang/Throwable;)V",
        l,
    )?;
    c.extend([
        W::I32Or,
        W::If(EMPTY),
        W::StructNewDefault(ty),
        W::LocalTee(WRAPPER),
        W::LocalGet(TMP),
        W::Call(init),
        W::LocalGet(WRAPPER),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(TMP),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn select_root<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let element = l.classes.load_builtin(J(JAXBElement));
    c.push(W::LocalGet(0));
    l.type_test(element, c);
    c.extend([
        W::If(EMPTY),
        W::LocalGet(0),
        W::Call(virtual_call(J(JAXBElement), "getDeclaredType", TYPE, l)?),
        W::LocalSet(KIND),
        W::Else,
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Object, "getClass", TYPE, l)?),
        W::LocalSet(KIND),
        W::Block(EMPTY),
    ]);
    // Use the inferred bean name only for classes without @XmlRootElement.
    let string = l.classes.load_builtin(Builtin::String);
    let mut inferred = vec![(string, "string".to_owned())];
    for model in binding::models(l)?.into_iter().filter(|m| !m.root) {
        inferred.push((model.id, model.name));
    }
    let (q, init) = collections::constructor(
        class,
        Builtin::Document(D::XmlQualifiedName),
        "(Ljava/lang/String;)V",
        l,
    )?;
    let (ty, wrap) = collections::constructor(class, J(JAXBElement), SHORT, l)?;
    for (id, name) in inferred {
        c.extend([
            W::LocalGet(KIND),
            W::Call(l.class_mirror(id).1),
            W::RefEq,
            W::If(EMPTY),
            W::StructNewDefault(q),
            W::LocalTee(TMP),
            W::Call(word(&name, l)),
            W::Call(init),
            W::StructNewDefault(ty),
            W::LocalTee(WRAPPER),
            W::LocalGet(TMP),
            W::LocalGet(KIND),
            W::LocalGet(0),
            W::Call(wrap),
            W::LocalGet(WRAPPER),
            W::LocalSet(0),
            W::Br(1),
            W::End,
        ]);
    }
    c.extend([W::End, W::End]);
    Ok(())
}
