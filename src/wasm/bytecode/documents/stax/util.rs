//! Forward through the Java interfaces so custom readers and nested delegates
//! see exactly the same calls as the built-in StAX cursors.
use super::*;

type Signature = (&'static str, &'static str);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) struct Delegate(Builtin, Signature);

fn methods(class: Class) -> Vec<Delegate> {
    let (reader, set, get) = match class {
        EventReaderDelegate => (
            XmlEventReader,
            "(Ljavax/xml/stream/XMLEventReader;)V",
            "()Ljavax/xml/stream/XMLEventReader;",
        ),
        StreamReaderDelegate | FilteredCursor => (
            XmlStreamReader,
            "(Ljavax/xml/stream/XMLStreamReader;)V",
            "()Ljavax/xml/stream/XMLStreamReader;",
        ),
        _ => return Vec::new(),
    };
    let mut result = vec![];
    let api = Builtin::Document(reader);
    for sig in [
        ("<init>", "()V"),
        ("<init>", set),
        ("setParent", set),
        ("getParent", get),
    ] {
        if class != FilteredCursor {
            result.push(Delegate(api, sig));
        }
    }
    for sig in Method::operation_signatures(reader).chain(events::Op::operation_signatures(reader))
    {
        if class != FilteredCursor || !matches!(sig.0, "next" | "nextTag") {
            result.push(Delegate(api, sig));
        }
    }
    if reader == XmlEventReader {
        let iter = Builtin::Collections(crate::wasm::bytecode::collections::Class::Iterator);
        result.push(Delegate(iter, ("next", "()Ljava/lang/Object;")));
        result.push(Delegate(iter, ("remove", "()V")));
    }
    result
}

pub(super) fn signatures(class: Class) -> impl Iterator<Item = Signature> {
    methods(class).into_iter().map(|d| d.1)
}

pub(super) fn find(class: Class, name: &str, desc: &str) -> Option<Delegate> {
    methods(class).into_iter().find(|d| d.1 == (name, desc))
}

impl Delegate {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let Self(api, (name, desc)) = self;
        match (name, desc) {
            ("<init>", "()V") => {}
            ("<init>" | "setParent", _) => c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                streams::store(class, 0),
            ]),
            ("getParent", _) => field(class, 0, 0, c),
            _ => {
                field(class, 0, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                throw(Builtin::NullPointerException, l, c);
                c.push(W::End);
                field(class, 0, 0, c);
                let count = l.signature(desc)?.params.len() as u32;
                c.extend((1..=count).map(W::LocalGet));
                c.push(W::Call(virtual_call(api, name, desc, l)?));
            }
        }
        Ok(())
    }
}
