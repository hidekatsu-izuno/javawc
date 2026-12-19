//! Application subclasses supply the MTOM and SwA callbacks. The base
//! implementation opts out of XOP until a subclass overrides isXOPPackage.
use super::*;
use crate::wasm::bytecode::collections;

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (AttachmentMarshaller | AttachmentUnmarshaller, "<init>", "()V") => Op::Noop,
    (AttachmentMarshaller | AttachmentUnmarshaller, "isXOPPackage", "()Z") => Op::Attachment,
    (AttachmentMarshaller, "addMtomAttachment", "(Ljakarta/activation/DataHandler;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;" | "([BIILjava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;") => Op::Abstract,
    (AttachmentMarshaller, "addSwaRefAttachment", "(Ljakarta/activation/DataHandler;)Ljava/lang/String;") => Op::Abstract,
    (AttachmentUnmarshaller, "getAttachmentAsDataHandler", "(Ljava/lang/String;)Ljakarta/activation/DataHandler;") => Op::Abstract,
    (AttachmentUnmarshaller, "getAttachmentAsByteArray", "(Ljava/lang/String;)[B") => Op::Abstract,

    // JAXB callbacks can carry object-backed content without an Activation
    // provider, MIME registry or DataSource.
    (DataHandler, "<init>", "(Ljava/lang/Object;Ljava/lang/String;)V") => Op::Attachment,
    (DataHandler, "getContent", "()Ljava/lang/Object;") => Op::Get(0),
    (DataHandler, "getContentType", "()Ljava/lang/String;") => Op::Get(1),
    (DataHandler, "getInputStream", "()Ljava/io/InputStream;") => Op::Attachment,
    (DataHandler, "getName", "()Ljava/lang/String;") => Op::Attachment,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.name.as_str() {
        "isXOPPackage" => c.push(W::I32Const(0)),
        "getName" => c.push(W::RefNull(NULL_REF)),
        "getInputStream" => {
            let bytes = l.classes.load("[B")?;
            let (stream, init) =
                collections::constructor(class, Builtin::ByteArrayInputStream, "([B)V", l)?;
            field(class, 0, 0, c);
            l.type_test(bytes, c);
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            c.extend(exceptions::throw_new(l.exception(Builtin::IOException)));
            c.extend([W::End, W::StructNewDefault(stream), W::LocalTee(1)]);
            field(class, 0, 0, c);
            c.extend([W::Call(init), W::LocalGet(1)]);
            return Ok(vec![PAYLOAD]);
        }
        "<init>" => {
            for index in 0..2 {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(index + 1),
                    set(class, index),
                ]);
            }
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
