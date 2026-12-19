//! DOM Level 3 state. User values and handlers stay in the WasmGC heap.
use super::super::virtual_call;
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, concat};

use crate::wasm::bytecode::Code;
const DATA: u32 = 4;
const DATA_OWNER: u32 = 4;
const CONFIG: u32 = 5;
const HANDLER: &str =
    "(SLjava/lang/String;Ljava/lang/Object;Lorg/w3c/dom/Node;Lorg/w3c/dom/Node;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Action {
    Normalize,
    Standalone,
    Rename,
    Config,
    Feature(bool),
    Data(bool),
    Type,
    SchemaName(i32),
    Derived,
    SchemaDerived,
    Names,
    Parameter(u8),
    Item,
    Count,
    Contains,
}

fn put(k: u32, slot: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: k,
        field_index: slot,
    }
}
fn assign(k: u32, local: u32, slot: u32, value: W<'static>, c: &mut Code) {
    c.extend([W::LocalGet(local), cast(k), value, put(k, slot)]);
}

impl Action {
    pub(super) fn emit<R: Read + Seek>(
        self,
        k: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Normalize => {
                // DOMConfiguration controls normalizeDocument only. Plain
                // Node.normalize always keeps comments and CDATA sections.
                field(k, CONFIG, 0, c);
                c.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                let config = instance(DomConfigImpl, l);
                let unbox = virtual_call(
                    Builtin::Wrapper(Primitive::Boolean),
                    "booleanValue",
                    "()Z",
                    l,
                )?;
                for (slot, flag) in [(0, 1), (2, 2)] {
                    field(config, slot, 1, c);
                    c.extend([
                        W::Call(unbox),
                        W::I32Eqz,
                        W::I32Const(flag),
                        W::I32Mul,
                        W::LocalGet(2),
                        W::I32Or,
                        W::LocalSet(2),
                    ]);
                }
                c.push(W::End);
                let mut locals = vec![PAYLOAD, ValType::I32];
                Mutation::new(3).normalize(Some(2), &mut locals, l, c)?;
                native(k, 0, c);
                c.extend([
                    W::I32Const(doc::DOM_NORMALIZE_DOCUMENT),
                    W::LocalGet(2),
                    W::I32Add,
                    NULL_CHARS,
                ]);
                let status = 1 + locals.len() as u32;
                locals.push(ValType::I32);
                extensions::range::mutate(Import::DomRangeBulk, status, &mut locals, l, c);
                return Ok(locals);
            }
            Self::Standalone => {
                native(k, 0, c);
                c.extend([
                    W::I32Const(doc::DOM_STANDALONE_ON),
                    W::I32Const(doc::DOM_STANDALONE_OFF),
                    W::LocalGet(1),
                    W::Select,
                    NULL_CHARS,
                    NULL_CHARS,
                    NULL_CHARS,
                    W::Call(l.import(Import::DomSet)),
                    W::Drop,
                ]);
            }
            Self::Rename => {
                nonnull(1, l, c);
                let base = l.classes.load_builtin(Builtin::Document(NodeImpl));
                checked_node(1, doc::DOM_NOT_SUPPORTED_ERR, l, c);
                c.push(W::Drop);
                field(base, doc::DOM_OWNER_FIELD as u32, 1, c);
                c.extend([W::LocalGet(0), W::RefEq, W::I32Eqz, W::If(BlockType::Empty)]);
                throw_dom([W::I32Const(doc::DOM_WRONG_DOCUMENT_ERR)], l, c);
                c.push(W::End);
                native(base, 1, c);
                c.push(W::I32Const(doc::DOM_RENAME));
                string_chars(3, true, l, c)?;
                string_chars(2, true, l, c)?;
                c.extend([
                    NULL_CHARS,
                    W::Call(l.import(Import::DomSet)),
                    W::LocalTee(4),
                    W::If(BlockType::Empty),
                ]);
                throw_dom([W::I32Const(0), W::LocalGet(4), W::I32Sub], l, c);
                c.push(W::End);
                notify(1, None, 4, 5, l, c)?;
                c.push(W::LocalGet(1));
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
            Self::Feature(get) => {
                extensions::Action::Provider.emit(k, NodeImpl, l, c)?;
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Document(DOMImplementation),
                        "hasFeature",
                        "(Ljava/lang/String;Ljava/lang/String;)Z",
                        l,
                    )?),
                ]);
                if get {
                    c.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(0),
                        W::Else,
                        NULL,
                        W::End,
                    ]);
                }
            }
            Self::Data(set) => return data(set, k, l, c),
            Self::Type => c.push(W::LocalGet(0)),
            Self::SchemaName(op) => {
                native(k, 0, c);
                field(k, 1, 0, c);
                c.extend([
                    W::I32Const(op),
                    W::I32Const(0),
                    W::ArrayNewDefault(l.classes.load("[C")?),
                    W::Call(l.import(Import::XmlSchemaItem)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    NULL,
                    W::Else,
                    W::LocalGet(1),
                    W::StructNew(l.runtime_string()),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Derived => {
                native(k, 0, c);
                string_chars(1, true, l, c)?;
                string_chars(2, true, l, c)?;
                c.extend([W::LocalGet(3), W::Call(l.import(Import::DomDerived))]);
            }
            Self::SchemaDerived => {
                native(k, 0, c);
                field(k, 1, 0, c);
                string_chars(1, true, l, c)?;
                string_chars(2, true, l, c)?;
                c.extend([W::LocalGet(3), W::Call(l.import(Import::XmlSchemaDerived))]);
            }
            Self::Config => config(k, CONFIG, l, c),
            Self::Names => c.push(W::LocalGet(0)),
            Self::Count => c.push(W::I32Const(PARAMETERS.len() as i32)),
            Self::Item => {
                for (i, (name, _)) in PARAMETERS.iter().enumerate() {
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(i as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::Call(concat::word(name, l)),
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(NULL);
            }
            Self::Contains | Self::Parameter(_) => parameters(self, k, l, c)?,
        }
        Ok(vec![])
    }
}

fn data<R: Read + Seek>(
    set: bool,
    k: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let record = instance(DomUserData, l);
    let current = if set { 4 } else { 2 };
    let previous = current + 1;
    let old = current + 2;
    nonnull(1, l, c);
    if set {
        // A conservative native hint keeps the bulk path available to
        // documents that never register a handler. Values stay in WasmGC.
        c.extend([
            W::LocalGet(3),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        native(k, 0, c);
        c.extend([
            W::I32Const(doc::DOM_COPY_HANDLER),
            NULL_CHARS,
            NULL_CHARS,
            NULL_CHARS,
            W::Call(l.import(Import::DomSet)),
            W::Drop,
            W::End,
        ]);
    }
    field(k, DATA, 0, c);
    c.extend([
        W::LocalSet(current),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(record, DATA_OWNER, current, c);
    field(k, doc::DOM_OWNER_FIELD as u32, 0, c);
    c.push(W::RefEq);
    field(record, 0, current, c);
    c.extend([
        W::LocalGet(1),
        W::Call(l.string_equals()),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(record, 1, current, c);
    if set {
        c.extend([
            W::LocalSet(old),
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(previous),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(k),
        ]);
        field(record, 3, current, c);
        c.extend([put(k, DATA), W::Else, W::LocalGet(previous), cast(record)]);
        field(record, 3, current, c);
        c.extend([put(record, 3), W::End, W::Else]);
        assign(record, current, 1, W::LocalGet(2), c);
        assign(record, current, 2, W::LocalGet(3), c);
        c.extend([W::End, W::LocalGet(old)]);
    }
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(current),
        W::LocalSet(previous),
    ]);
    field(record, 3, current, c);
    c.extend([W::LocalSet(current), W::Br(0), W::End, W::End]);
    if set {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(k),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
        ]);
        field(k, DATA, 0, c);
        field(k, doc::DOM_OWNER_FIELD as u32, 0, c);
        c.extend([W::StructNew(record), put(k, DATA), W::End]);
    }
    c.push(NULL);
    Ok(vec![PAYLOAD; 3])
}

// Complete removal while the original document still owns the subtree.
// This repairs live ranges and dispatches callbacks before the native
// transfer takes locks on both trees.
pub(super) fn detach_for_adoption<R: Read + Seek>(
    parent: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    for (first, second, error) in [
        (DocumentImpl, DocumentTypeImpl, doc::DOM_NOT_SUPPORTED_ERR),
        (EntityImpl, NotationImpl, 7), // NO_MODIFICATION_ALLOWED_ERR
    ] {
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(instance(first, l))),
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(instance(second, l))),
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        throw_dom([W::I32Const(error)], l, c);
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(instance(AttrImpl, l))),
        W::If(BlockType::Empty),
    ]);
    for (child, get, result, owner, remove, signature) in [
        (
            Attr,
            "getOwnerElement",
            XML_ELEMENT,
            Element,
            "removeAttributeNode",
            "(Lorg/w3c/dom/Attr;)Lorg/w3c/dom/Attr;",
        ),
        (
            Node,
            "getParentNode",
            XML_NODE,
            Node,
            "removeChild",
            NODE_ARG,
        ),
    ] {
        if child == Node {
            c.push(W::Else);
        }
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(Builtin::Document(child), get, result, l)?),
            W::LocalTee(parent),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(parent),
            W::LocalGet(1),
            W::Call(virtual_call(
                Builtin::Document(owner),
                remove,
                signature,
                l,
            )?),
            W::Drop,
            W::End,
        ]);
    }
    c.push(W::End);
    Ok(())
}

// Xerces stores user data per document. Only the adopted root takes its
// records with it. Descendants recover their records if moved back.
pub(super) fn adopt_data<R: Read + Seek>(
    base: u32,
    current: u32,
    previous_owner: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    let record = instance(DomUserData, l);
    field(base, DATA, 1, c);
    c.extend([
        W::LocalSet(current),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(record, DATA_OWNER, current, c);
    c.extend([
        W::LocalGet(previous_owner),
        W::RefEq,
        W::If(BlockType::Empty),
    ]);
    assign(record, current, DATA_OWNER, W::LocalGet(0), c);
    c.push(W::End);
    field(record, 3, current, c);
    c.extend([W::LocalSet(current), W::Br(0), W::End, W::End]);
}

pub(super) fn notify<R: Read + Seek>(
    src: u32,
    dst: Option<u32>,
    op: i32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    notify_op(src, dst, W::I32Const(op), tmp, l, c)
}

fn notify_op<R: Read + Seek>(
    src: u32,
    dst: Option<u32>,
    op: W<'static>,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let record = instance(DomUserData, l);
    let base = l.classes.load_builtin(Builtin::Document(NodeImpl));
    field(base, DATA, src, c);
    c.extend([
        W::LocalSet(tmp),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(tmp),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(record, DATA_OWNER, tmp, c);
    field(base, doc::DOM_OWNER_FIELD as u32, src, c);
    c.push(W::RefEq);
    field(record, 2, tmp, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    field(record, 2, tmp, c);
    c.push(op);
    field(record, 0, tmp, c);
    field(record, 1, tmp, c);
    c.extend([
        W::LocalGet(src),
        dst.map_or(NULL, W::LocalGet),
        W::Call(virtual_call(
            Builtin::Document(UserDataHandler),
            "handle",
            HANDLER,
            l,
        )?),
        W::End,
    ]);
    field(record, 3, tmp, c);
    c.extend([W::LocalSet(tmp), W::Br(0), W::End, W::End]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Param {
    Flag(bool),
    Fixed(bool),
    Reference(Builtin),
}
use Param::*;
pub(in crate::wasm::bytecode::documents) const PARAMETERS: &[(&str, Param)] = &[
    ("comments", Flag(true)),
    ("datatype-normalization", Flag(false)),
    ("cdata-sections", Flag(true)),
    ("entities", Flag(true)),
    ("split-cdata-sections", Flag(true)),
    ("namespaces", Flag(true)),
    ("validate", Flag(false)),
    ("infoset", Flag(false)),
    ("normalize-characters", Fixed(false)),
    ("canonical-form", Fixed(false)),
    ("validate-if-schema", Fixed(false)),
    ("check-character-normalization", Fixed(false)),
    ("well-formed", Flag(true)),
    ("namespace-declarations", Flag(true)),
    ("element-content-whitespace", Fixed(true)),
    (
        "error-handler",
        Reference(Builtin::Document(DOMErrorHandler)),
    ),
    ("schema-type", Reference(Builtin::String)),
    ("schema-location", Reference(Builtin::String)),
    (
        "resource-resolver",
        Reference(Builtin::Document(LSResourceResolver)),
    ),
    ("format-pretty-print", Flag(false)),
    ("xml-declaration", Flag(true)),
    ("discard-default-content", Flag(true)),
];

pub(super) fn config<R: Read + Seek>(k: u32, slot: u32, l: &mut Linker<R>, c: &mut Code) {
    field(k, slot, 0, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(k),
    ]);
    new_config(None, l, c);
    c.extend([put(k, slot), W::End]);
    field(k, slot, 0, c);
}

// Both DOMConfiguration and the LS parser factory accept a nullable
// schema language. An unknown URI is ignored by setParameter but rejected
// by createLSParser.
pub(super) fn valid_schema_type<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([W::LocalGet(local), W::RefIsNull]);
    for uri in [
        "http://www.w3.org/2001/XMLSchema",
        "http://www.w3.org/TR/REC-xml",
    ] {
        c.extend([
            W::Call(concat::word(uri, l)),
            W::LocalGet(local),
            W::Call(l.string_equals()),
            W::I32Or,
        ]);
    }
}

pub(super) fn new_config<R: Read + Seek>(
    parser_schema: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Code,
) {
    let boolean = l.wrapper_factory(Primitive::Boolean);
    for &(name, kind) in PARAMETERS {
        match (parser_schema, name, kind) {
            (Some(local), "schema-type", _) => c.push(W::LocalGet(local)),
            (Some(_), "entities" | "cdata-sections", _) => {
                c.extend([W::I32Const(0), W::Call(boolean)])
            }
            (_, _, Flag(b) | Fixed(b)) => c.extend([W::I32Const(i32::from(b)), W::Call(boolean)]),
            (_, _, Reference(_)) => c.push(NULL),
        }
    }
    c.push(W::StructNew(instance(DomConfigImpl, l)));
}

fn parameters<R: Read + Seek>(
    action: Action,
    k: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let boolean = Builtin::Wrapper(Primitive::Boolean);
    let equals = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    let unbox = virtual_call(boolean, "booleanValue", "()Z", l)?;
    for (i, &(name, kind)) in PARAMETERS.iter().enumerate() {
        let slot = i as u32;
        c.extend([
            W::Call(concat::word(name, l)),
            W::LocalGet(1),
            W::Call(if matches!(action, Action::Contains) {
                l.string_equals()
            } else {
                equals
            }),
            W::If(BlockType::Empty),
        ]);
        match action {
            Action::Contains => c.push(W::I32Const(1)),
            Action::Parameter(0) => field(k, slot, 0, c),
            _ => {
                let ty = match kind {
                    Reference(t) => t,
                    _ => boolean,
                };
                let id = l.classes.load_builtin(ty);
                c.push(W::LocalGet(2));
                l.type_test(id, c);
                if matches!(kind, Reference(_)) {
                    c.extend([W::LocalGet(2), W::RefIsNull, W::I32Or]);
                }
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                if matches!(action, Action::Parameter(2)) {
                    c.extend([W::I32Const(0), W::Return]);
                } else {
                    throw_dom([W::I32Const(17)], l, c);
                }
                c.push(W::End);
                if name == "schema-type" {
                    valid_schema_type(2, l, c);
                    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    if matches!(action, Action::Parameter(2)) {
                        c.push(W::I32Const(0));
                    }
                    c.extend([W::Return, W::End]);
                }
                if let Fixed(required) = kind {
                    c.extend([
                        W::LocalGet(2),
                        W::Call(unbox),
                        W::I32Const(i32::from(required)),
                        W::I32Ne,
                        W::If(BlockType::Empty),
                    ]);
                    if matches!(action, Action::Parameter(2)) {
                        c.extend([W::I32Const(0), W::Return]);
                    } else {
                        throw_dom([W::I32Const(9)], l, c);
                    }
                    c.push(W::End);
                }
                if matches!(action, Action::Parameter(2)) {
                    c.push(W::I32Const(1));
                } else {
                    assign(k, 0, slot, W::LocalGet(2), c);
                    if name == "infoset" || name == "datatype-normalization" {
                        c.extend([W::LocalGet(2), W::Call(unbox), W::If(BlockType::Empty)]);
                        let updates: &[(u32, bool)] = if name == "infoset" {
                            &[
                                (0, true),
                                (1, false),
                                (2, false),
                                (3, false),
                                (5, true),
                                (12, true),
                                (13, true),
                            ]
                        } else {
                            &[(6, true)]
                        };
                        for &(index, value) in updates {
                            c.extend([
                                W::LocalGet(0),
                                cast(k),
                                W::I32Const(i32::from(value)),
                                W::Call(l.wrapper_factory(Primitive::Boolean)),
                                put(k, index),
                            ]);
                        }
                        c.push(W::End);
                    }
                }
            }
        }
        c.extend([W::Return, W::End]);
    }
    if matches!(action, Action::Contains | Action::Parameter(2)) {
        c.push(W::I32Const(0));
    } else {
        throw_dom([W::I32Const(8)], l, c);
    }
    Ok(())
}

// Resolve each published source through its document's wrapper cache.
// Handlers and their values stay in WasmGC, including during nested copies.
pub(super) fn copy_notifications<R: Read + Seek>(
    status: u32,
    importing: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let kind = status + 1;
    let root = status + 4;
    let tmp = status + 5;
    let cursor = status + 6;
    let op = status + 7;
    let source_id = status + 8;
    let target_id = status + 9;
    let source = status + 10;
    let target = status + 11;
    let origin = status + 12;
    let destination = status + 13;
    let base = l.classes.load_builtin(Builtin::Document(NodeImpl));
    let next = l.import(Import::DomCopyNext);
    for (node, document) in [(u32::from(importing), origin), (root, destination)] {
        field(base, doc::DOM_OWNER_FIELD as u32, node, c);
        c.extend([
            W::LocalTee(document),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(node),
            W::LocalSet(document),
            W::End,
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefAsNonNull,
        W::I32Const(0),
        W::Call(next),
        W::LocalSet(target_id),
        W::LocalSet(source_id),
        W::LocalSet(kind),
        W::LocalTee(op),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    c.extend([
        W::LocalGet(op),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    throw_dom([W::I32Const(0), W::LocalGet(op), W::I32Sub], l, c);
    c.push(W::End);
    for (id, document, node) in [
        (source_id, origin, source),
        (target_id, destination, target),
    ] {
        c.extend([
            W::LocalGet(kind),
            W::LocalGet(id),
            W::LocalGet(document),
            W::Call(l.dom_node()),
            W::LocalSet(node),
        ]);
    }
    exceptions::open_catch(c);
    notify_op(source, Some(target), W::LocalGet(op), tmp, l, c)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    // Clear the transient pre-attachment view even when the handler throws.
    c.extend([
        W::LocalGet(cursor),
        W::RefAsNonNull,
        W::I32Const(1),
        W::Call(next),
        W::Drop,
        W::Drop,
        W::Drop,
        W::Drop,
        W::Throw(TAG),
        W::End,
        W::End,
    ]);
    Ok(vec![
        EXTERN,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}
