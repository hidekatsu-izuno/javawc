//! Java PolicyNode objects backed by the validated OpenSSL graph.

use super::*;

mod expected;

const GRAPH: u32 = 0;
const ID: u32 = 1;
const DEPTH: u32 = 2;
const CRITICAL: u32 = 3;
const PARENT: u32 = 4;
const CHILDREN: u32 = 5;
const POLICY: u32 = 6;
const QUALIFIERS: u32 = 7;
const COLLECTIONS: Builtin = Builtin::Collections(Collection::Collections);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const HASH_SET: Builtin = Builtin::Collections(Collection::HashSet);

const GRAPH_LOCAL: u32 = 34;
const COUNT: u32 = 35;
const NODES: u32 = 36;
const INDEX: u32 = 37;
const PARENT_INDEX: u32 = 38;
const NODE_DEPTH: u32 = 39;
const NODE_CRITICAL: u32 = 40;
const NODE_NAME: u32 = 41;
const ENCODED: u32 = 42;
const NODE: u32 = 43;
const CHILDREN_LOCAL: u32 = 44;
const QUALIFIERS_LOCAL: u32 = 45;
const QUALIFIER_INDEX: u32 = 46;
pub(super) const RESULT: u32 = 47;

pub(in crate::wasm::bytecode::crypto) const FIELDS: &[ValType] = &[
    EXTERN,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];
pub(super) const LOCALS: &[ValType] = &[
    EXTERN,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
];

pub(super) fn node<R: Read + Seek>(
    method: Policy,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match method {
        Policy::Parent => field(class, PARENT, 0, code),
        Policy::Depth => field(class, DEPTH, 0, code),
        Policy::Identifier => field(class, POLICY, 0, code),
        Policy::Critical => field(class, CRITICAL, 0, code),
        Policy::Qualifiers => field(class, QUALIFIERS, 0, code),
        Policy::Children => {
            let list = static_call(
                class,
                COLLECTIONS,
                "unmodifiableList",
                "(Ljava/util/List;)Ljava/util/List;",
                linker,
            )?;
            let iterator = virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", linker)?;
            field(class, CHILDREN, 0, code);
            code.extend([W::Call(list), W::Call(iterator)]);
        }
        Policy::Expected => expected::emit(class, linker, code)?,
        Policy::Text => {
            let chars = linker.classes.load("[C")?;
            field(class, GRAPH, 0, code);
            code.push(W::RefAsNonNull);
            field(class, ID, 0, code);
            code.extend([
                W::I32Const(0),
                W::ArrayNewDefault(chars),
                W::Call(linker.import(Import::CertificatePolicyText)),
                W::StructNew(linker.runtime_string()),
            ]);
        }
    }
    Ok(())
}

pub(super) fn is_empty(class: u32, code: &mut Vec<W<'static>>) {
    field(class, GRAPH, 0, code);
    code.push(W::RefIsNull);
}

pub(super) fn build<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let certs = linker.classes.load(CERT_ARRAY)?;
    let initial = virtual_call(PARAMS, "getInitialPolicies", "()Ljava/util/Set;", linker)?;
    let to_array = virtual_call(SET, "toArray", TO_ARRAY, linker)?;
    let policies = linker.classes.load("[Ljava/lang/String;")?;
    let node = instance(Class::PkixPolicyRoot, linker);
    let nodes = linker
        .classes
        .load("[Lsun/security/provider/certpath/PolicyNodeImpl;")?;
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    let qualifiers = linker.classes.load("[[B")?;
    let (list, init) = collections::constructor(caller, ARRAY_LIST, "()V", linker)?;
    let add = virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::LocalGet(STATUS),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NATIVE_CHAIN),
        cast(certs),
        W::LocalGet(2),
        W::Call(initial),
        W::I32Const(0),
        W::ArrayNewDefault(policies),
        W::Call(to_array),
        cast(policies),
    ]);
    options(linker, code)?;
    code.extend([
        W::Call(linker.import(Import::CertificatePolicyTreeOptions)),
        W::LocalSet(GRAPH_LOCAL),
        W::LocalSet(COUNT),
        W::LocalSet(INVALID_INDEX),
        W::LocalSet(STATUS),
        W::LocalGet(COUNT),
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::ArrayNewDefault(nodes),
        W::LocalSet(NODES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(GRAPH_LOCAL),
        W::RefAsNonNull,
        W::LocalGet(INDEX),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::I32Const(0),
        W::ArrayNewDefault(qualifiers),
        W::Call(linker.import(Import::CertificatePolicyNode)),
        W::LocalSet(ENCODED),
        W::StructNew(linker.runtime_string()),
        W::LocalSet(NODE_NAME),
        W::LocalSet(NODE_CRITICAL),
        W::LocalSet(NODE_DEPTH),
        W::LocalSet(PARENT_INDEX),
        W::StructNewDefault(list),
        W::LocalTee(CHILDREN_LOCAL),
        W::Call(init),
    ]);
    qualifier_set(caller, qualifiers, linker, code)?;
    code.extend([
        W::LocalGet(GRAPH_LOCAL),
        W::LocalGet(INDEX),
        W::LocalGet(NODE_DEPTH),
        W::LocalGet(NODE_CRITICAL),
    ]);
    parent(nodes, code);
    code.extend([
        W::LocalGet(CHILDREN_LOCAL),
        W::LocalGet(NODE_NAME),
        W::LocalGet(QUALIFIERS_LOCAL),
        W::StructNew(node),
        W::LocalSet(NODE),
        W::LocalGet(NODES),
        cast(nodes),
        W::LocalGet(INDEX),
        W::LocalGet(NODE),
        W::ArraySet(nodes),
        W::LocalGet(INDEX),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NODE),
        W::LocalSet(RESULT),
        W::Else,
        W::LocalGet(NODES),
        cast(nodes),
        W::LocalGet(PARENT_INDEX),
        W::ArrayGet(nodes),
        cast(node),
        W::StructGet {
            struct_type_index: node,
            field_index: CHILDREN,
        },
        W::LocalGet(NODE),
        W::Call(add),
        W::Drop,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn parent(nodes: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(PARENT_INDEX),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(NODES),
        cast(nodes),
        W::LocalGet(PARENT_INDEX),
        W::ArrayGet(nodes),
        W::End,
    ]);
}

fn qualifier_set<R: Read + Seek>(
    caller: u32,
    qualifiers: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (set, init_set) = collections::constructor(caller, HASH_SET, "()V", linker)?;
    let (qualifier, init_qualifier) = collections::constructor(
        caller,
        Builtin::Crypto(Class::PolicyQualifierInfo),
        "([B)V",
        linker,
    )?;
    let add = virtual_call(HASH_SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    let immutable = static_call(
        caller,
        COLLECTIONS,
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(set),
        W::LocalTee(QUALIFIERS_LOCAL),
        W::Call(init_set),
        W::I32Const(0),
        W::LocalSet(QUALIFIER_INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(QUALIFIER_INDEX),
        W::LocalGet(ENCODED),
        cast(qualifiers),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(QUALIFIERS_LOCAL),
        W::StructNewDefault(qualifier),
        W::LocalTee(NODE),
        W::LocalGet(ENCODED),
        cast(qualifiers),
        W::LocalGet(QUALIFIER_INDEX),
        W::ArrayGet(qualifiers),
        W::Call(init_qualifier),
        W::LocalGet(NODE),
        W::Call(add),
        W::Drop,
        W::LocalGet(QUALIFIER_INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(QUALIFIER_INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(QUALIFIERS_LOCAL),
        W::Call(immutable),
        W::LocalSet(QUALIFIERS_LOCAL),
    ]);
    Ok(())
}

fn options<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    code.push(W::I32Const(0));
    for (name, flag) in [
        ("isExplicitPolicyRequired", status::POLICY_EXPLICIT),
        ("isPolicyMappingInhibited", status::POLICY_INHIBIT_MAPPING),
        ("isAnyPolicyInhibited", status::POLICY_INHIBIT_ANY),
        (
            "getPolicyQualifiersRejected",
            status::POLICY_REJECT_QUALIFIERS,
        ),
    ] {
        let get = virtual_call(PARAMS, name, "()Z", linker)?;
        code.extend([
            W::LocalGet(2),
            W::Call(get),
            W::I32Eqz,
            W::I32Eqz,
            W::I32Const(flag),
            W::I32Mul,
            W::I32Or,
        ]);
    }
    Ok(())
}
