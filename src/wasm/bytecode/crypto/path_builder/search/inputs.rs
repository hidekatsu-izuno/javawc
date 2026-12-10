//! Read selectors, trust anchors and available certificates through Java APIs.

use super::*;

const X509: Builtin = Builtin::Crypto(Class::X509Certificate);
const SUBJECT_NAME: &str = "()Ljavax/security/auth/x500/X500Principal;";
const TARGET_SELECTOR: &str = "()Ljava/security/cert/CertSelector;";
const MATCH: &str = "(Ljava/security/cert/Certificate;)Z";

pub(super) fn collect<R: Read + Seek>(
    caller: u32,
    arrays: &Arrays,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (list, init) = collections::constructor(caller, ARRAY_LIST, "()V", linker)?;
    for output in [TARGET_LIST, CANDIDATE_LIST, ANCHOR_LIST, ANCHOR_CERT_LIST] {
        code.extend([
            W::StructNewDefault(list),
            W::LocalTee(output),
            W::Call(init),
        ]);
    }
    let add = virtual_call(ARRAY_LIST, "add", ADD, linker)?;
    let get_selector = virtual_call(PARAMS, "getTargetCertConstraints", TARGET_SELECTOR, linker)?;
    let selector = linker.classes.load_builtin(SELECTOR);
    code.extend([
        W::LocalGet(PARAMETERS),
        W::Call(get_selector),
        W::LocalTee(CRITERIA),
        W::RefTestNonNull(HeapType::Concrete(selector)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        PARAMETER_ERROR,
        "the targetCertConstraints parameter must be an X509CertSelector",
        linker,
        code,
    );
    code.push(W::End);
    let configured_subject = virtual_call(SELECTOR, "getSubject", SUBJECT_NAME, linker)?;
    let configured_cert = virtual_call(SELECTOR, "getCertificate", CERT, linker)?;
    let subject = virtual_call(X509, "getSubjectX500Principal", SUBJECT_NAME, linker)?;
    let matches = virtual_call(SELECTOR, "match", MATCH, linker)?;
    code.extend([
        W::LocalGet(CRITERIA),
        W::Call(configured_subject),
        W::LocalSet(SUBJECT),
        W::LocalGet(CRITERIA),
        W::Call(configured_cert),
        W::LocalTee(PINNED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(SUBJECT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(PINNED),
        W::Call(subject),
        W::LocalSet(SUBJECT),
        W::End,
        W::LocalGet(CRITERIA),
        W::LocalGet(PINNED),
        W::Call(matches),
        W::If(BlockType::Empty),
    ]);
    append(TARGET_LIST, PINNED, add, code);
    code.extend([W::End, W::End]);
    anchors(add, matches, linker, code)?;
    stores(add, matches, subject, linker, code)?;
    code.extend([W::LocalGet(SUBJECT), W::RefIsNull, W::If(BlockType::Empty)]);
    fail(
        PARAMETER_ERROR,
        "Could not determine unique target subject",
        linker,
        code,
    );
    code.push(W::End);

    let to_array = virtual_call(ARRAY_LIST, "toArray", TO_ARRAY, linker)?;
    for (source, target, ty) in [
        (TARGET_LIST, TARGETS, arrays.certificates),
        (CANDIDATE_LIST, CANDIDATES, arrays.certificates),
        (ANCHOR_LIST, ANCHORS, arrays.anchors),
        (ANCHOR_CERT_LIST, ANCHOR_CERTS, arrays.certificates),
    ] {
        code.extend([
            W::LocalGet(source),
            W::I32Const(0),
            W::ArrayNewDefault(ty),
            W::Call(to_array),
            W::LocalSet(target),
        ]);
    }
    Ok(())
}

fn anchors<R: Read + Seek>(
    add: u32,
    matches: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let anchors = virtual_call(PARAMS, "getTrustAnchors", "()Ljava/util/Set;", linker)?;
    let iterate = virtual_call(SET, "iterator", ITERATE, linker)?;
    let next = virtual_call(ITERATOR, "next", GET_OBJECT, linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", HAS_NEXT, linker)?;
    let get_cert = virtual_call(ANCHOR, "getTrustedCert", CERT, linker)?;
    let get_constraints = virtual_call(ANCHOR, "getNameConstraints", "()[B", linker)?;
    code.extend([
        W::LocalGet(PARAMETERS),
        W::Call(anchors),
        W::Call(iterate),
        W::LocalSet(VALUE_ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(VALUE_ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(VALUE_ITERATOR),
        W::Call(next),
        W::LocalTee(ELEMENT),
        W::Call(get_constraints),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    fail(
        PARAMETER_ERROR,
        "name constraints in trust anchor not supported",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(ELEMENT),
        W::Call(get_cert),
        W::LocalTee(CERTIFICATE),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    append(ANCHOR_LIST, ELEMENT, add, code);
    append(ANCHOR_CERT_LIST, CERTIFICATE, add, code);
    code.extend([
        W::LocalGet(CRITERIA),
        W::LocalGet(CERTIFICATE),
        W::Call(matches),
        W::If(BlockType::Empty),
    ]);
    append(TARGET_LIST, CERTIFICATE, add, code);
    code.extend([W::End, W::Br(0), W::End, W::End]);
    Ok(())
}

fn stores<R: Read + Seek>(
    add: u32,
    matches: u32,
    subject: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get_stores = virtual_call(PARAMS, "getCertStores", LIST_DESC, linker)?;
    let stores = virtual_call(LIST, "iterator", ITERATE, linker)?;
    let certificates = virtual_call(STORE, "getCertificates", SELECT, linker)?;
    let iterate = virtual_call(COLLECTION, "iterator", ITERATE, linker)?;
    let next = virtual_call(ITERATOR, "next", GET_OBJECT, linker)?;
    let has_next = virtual_call(ITERATOR, "hasNext", HAS_NEXT, linker)?;
    let x509 = linker.classes.load_builtin(X509);
    let store_error = linker.exception(Builtin::Crypto(Class::CertStoreError));
    code.extend([
        W::LocalGet(PARAMETERS),
        W::Call(get_stores),
        W::Call(stores),
        W::LocalSet(STORE_ITERATOR),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STORE_ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(STORE_ITERATOR),
        W::Call(next),
        W::RefNull(NULL_REF),
        W::Call(certificates),
        W::Call(iterate),
        W::LocalSet(VALUE_ITERATOR),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(store_error)),
        W::BrIf(1),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(VALUE_ITERATOR),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(VALUE_ITERATOR),
        W::Call(next),
        W::LocalTee(CERTIFICATE),
        W::RefTestNonNull(HeapType::Concrete(x509)),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    append(CANDIDATE_LIST, CERTIFICATE, add, code);
    code.extend([
        W::LocalGet(CRITERIA),
        W::LocalGet(CERTIFICATE),
        W::Call(matches),
        W::If(BlockType::Empty),
        W::LocalGet(SUBJECT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(CERTIFICATE),
        W::Call(subject),
        W::LocalSet(SUBJECT),
        W::End,
    ]);
    append(TARGET_LIST, CERTIFICATE, add, code);
    code.extend([W::End, W::Br(0), W::End, W::End, W::Br(0), W::End, W::End]);
    Ok(())
}

fn append(list: u32, item: u32, add: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(list), W::LocalGet(item), W::Call(add), W::Drop]);
}
