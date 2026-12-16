//! Adapt the Validator's LSResourceResolver to the SAX2 reader protocol.
use super::*;

const INPUT: u32 = 5;
const PUBLIC_ID: u32 = 6;
const SYSTEM_ID: u32 = 7;
const BASE: u32 = 8;
const CHARS: u32 = 9;
const BYTES: u32 = 10;
const DATA: u32 = 11;
const ENCODING: u32 = 12;
const STRING: &str = "()Ljava/lang/String;";

pub(super) fn resolve<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Arguments are name, publicId, baseURI, systemId. EntityResolver's
    // shorter overload delegates here through DefaultHandler2.
    field(class, 0, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        NONE,
        W::Return,
        W::End,
    ]);
    field(class, 0, 0, c);
    c.extend([
        literal("http://www.w3.org/TR/REC-xml", l),
        NONE,
        W::LocalGet(2),
        W::LocalGet(4),
        W::LocalGet(3),
        resolve_resource(l)?,
        W::LocalTee(INPUT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        NONE,
        W::Return,
        W::End,
    ]);
    for (slot, name, desc) in [
        (PUBLIC_ID, "getPublicId", STRING),
        (SYSTEM_ID, "getSystemId", STRING),
        (BASE, "getBaseURI", STRING),
        (CHARS, "getCharacterStream", "()Ljava/io/Reader;"),
        (BYTES, "getByteStream", "()Ljava/io/InputStream;"),
        (DATA, "getStringData", STRING),
        (ENCODING, "getEncoding", STRING),
    ] {
        c.extend([
            W::LocalGet(INPUT),
            W::Call(virtual_call(Builtin::Document(LSInput), name, desc, l)?),
            W::LocalSet(slot),
        ]);
    }
    // OpenJDK 8 calls all LSInput getters, but expands the requested ID
    // against the returned base. Later releases use the returned ID.
    if l.classes.target_release() == 8 {
        c.extend([W::LocalGet(4), W::LocalSet(SYSTEM_ID)]);
    }
    c.extend([
        W::LocalGet(BASE),
        W::RefIsNull,
        W::LocalGet(SYSTEM_ID),
        W::RefIsNull,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    transform::chars(BASE, false, l, c)?;
    transform::chars(SYSTEM_ID, false, l, c)?;
    c.extend([
        W::Call(l.import(Import::XmlSchemaSystemId)),
        W::StructNew(l.runtime_string()),
        W::LocalSet(SYSTEM_ID),
        W::End,
    ]);

    // Expose exactly one stream. Never consume or close an unselected stream.
    c.extend([
        W::LocalGet(CHARS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(BYTES),
        W::RefIsNull,
        W::LocalGet(DATA),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(DATA),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let reader = instance(StringReader, l);
    let init = l
        .construct(
            class,
            &MethodRef {
                class: StringReader.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;)V".into(),
            },
            reader,
            reader,
        )?
        .expect("StringReader constructor");
    c.extend([
        W::StructNewDefault(reader),
        W::LocalTee(CHARS),
        W::LocalGet(DATA),
        W::Call(init),
        W::End,
        W::End,
        W::Else,
        NONE,
        W::LocalSet(BYTES),
        W::End,
        W::LocalGet(BYTES),
        W::LocalGet(CHARS),
        W::LocalGet(SYSTEM_ID),
        W::LocalGet(PUBLIC_ID),
        W::LocalGet(ENCODING),
        W::StructNew(instance(InputSource, l)),
    ]);
    Ok(vec![PAYLOAD; 8])
}
