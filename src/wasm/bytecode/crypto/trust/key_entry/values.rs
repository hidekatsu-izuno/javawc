//! Defensive certificate-chain and attribute snapshots.

use super::*;

const COLLECTIONS: Builtin = Builtin::Collections(Collection::Collections);
const HASH_SET: Builtin = Builtin::Collections(Collection::HashSet);
const CERTIFICATE: Builtin = Builtin::Crypto(Certificate);
const X509: Builtin = Builtin::Crypto(X509Certificate);

pub(super) fn empty_set<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(static_call(
        class,
        COLLECTIONS,
        "emptySet",
        SET,
        linker,
    )?));
    Ok(())
}

pub(super) fn initialize<R: Read + Seek>(
    class: u32,
    private: bool,
    attributes: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let attribute = if private { 3 } else { 2 };
    let temporary = attribute + u32::from(attributes);
    for local in 1..temporary {
        non_null(local, linker, code);
    }
    let locals = if private {
        chain(class, temporary, linker, code)?;
        vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]
    } else if attributes {
        vec![PAYLOAD]
    } else {
        Vec::new()
    };
    set_field(class, 0, [W::LocalGet(1)], code);
    set_attributes(
        class,
        private,
        attributes,
        [attribute, temporary],
        linker,
        code,
    )?;
    Ok(locals)
}

fn set_attributes<R: Read + Seek>(
    class: u32,
    private: bool,
    supplied: bool,
    [attribute, temporary]: [u32; 2],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(0), cast(class)]);
    if supplied {
        let (set, init) =
            collections::constructor(class, HASH_SET, "(Ljava/util/Collection;)V", linker)?;
        let readonly = static_call(
            class,
            COLLECTIONS,
            "unmodifiableSet",
            "(Ljava/util/Set;)Ljava/util/Set;",
            linker,
        )?;
        code.extend([
            W::StructNewDefault(set),
            W::LocalTee(temporary),
            W::LocalGet(attribute),
            W::Call(init),
            W::LocalGet(temporary),
            W::Call(readonly),
        ]);
    } else {
        empty_set(class, linker, code)?;
    }
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: if private { 2 } else { 1 },
    });
    Ok(())
}

fn chain<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let first = array + 1;
    let kind = array + 2;
    let length = array + 3;
    let cursor = array + 4;
    linker.classes.load("[Ljava/security/cert/Certificate;")?;
    let certs = linker.classes.reference_array().unwrap();
    let get_type = virtual_call(CERTIFICATE, "getType", STRING, linker)?;
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    let illegal = Builtin::IllegalArgumentException;
    code.extend([
        W::LocalGet(2),
        W::Call(linker.array_helper(ArrayHelper::Clone)),
        W::LocalTee(array),
        cast(certs),
        W::ArrayLen,
        W::LocalTee(length),
        W::I32Eqz,
    ]);
    reject(illegal, "invalid zero-length input chain", linker, code);
    code.extend([
        W::LocalGet(array),
        cast(certs),
        W::I32Const(0),
        W::ArrayGet(certs),
        W::LocalTee(first),
        W::Call(get_type),
        W::LocalSet(kind),
        W::I32Const(1),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(kind),
        W::LocalGet(array),
        cast(certs),
        W::LocalGet(cursor),
        W::ArrayGet(certs),
        W::Call(get_type),
        W::Call(equals),
        W::I32Eqz,
    ]);
    reject(
        illegal,
        "chain should have certificates of the same type",
        linker,
        code,
    );
    code.extend([
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
        W::End,
    ]);
    let public = virtual_call(
        CERTIFICATE,
        "getPublicKey",
        "()Ljava/security/PublicKey;",
        linker,
    )?;
    let algorithm = virtual_call(Builtin::Crypto(Key), "getAlgorithm", STRING, linker)?;
    code.extend([
        W::LocalGet(1),
        W::Call(algorithm),
        W::LocalGet(first),
        W::Call(public),
        W::Call(algorithm),
        W::Call(equals),
        W::I32Eqz,
    ]);
    reject(
        illegal,
        "private key algorithm does not match algorithm of public key in end entity certificate (at index 0)",
        linker,
        code,
    );

    let x509 = linker.builtin_instance(X509);
    let x509_array = linker
        .classes
        .load("[Ljava/security/cert/X509Certificate;")?;
    let arraycopy = static_call(
        class,
        Builtin::System,
        "arraycopy",
        "(Ljava/lang/Object;ILjava/lang/Object;II)V",
        linker,
    )?;
    code.extend([
        W::LocalGet(first),
        W::RefTestNonNull(HeapType::Concrete(x509)),
        W::LocalGet(array),
    ]);
    linker.type_test(x509_array, code);
    code.extend([
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(array),
        W::I32Const(0),
        W::LocalGet(length),
        W::ArrayNewDefault(x509_array),
        W::LocalTee(first),
        W::I32Const(0),
        W::LocalGet(length),
        W::Call(arraycopy),
        W::LocalGet(first),
        W::LocalSet(array),
        W::End,
    ]);
    set_field(class, 1, [W::LocalGet(array)], code);
    Ok(())
}

pub(super) fn describe<R: Read + Seek>(
    class: u32,
    kind: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    if kind != PrivateKeyEntry {
        let (prefix, owner, method) = if kind == SecretKeyEntry {
            (
                "Secret key entry with algorithm ",
                Builtin::Crypto(Key),
                "getAlgorithm",
            )
        } else {
            (
                "Trusted certificate entry:\r\n",
                Builtin::Object,
                "toString",
            )
        };
        code.push(literal(prefix, linker));
        field(class, 0, 0, code);
        code.extend([
            Call(virtual_call(owner, method, STRING, linker)?),
            Call(linker.concatenate_strings(2)),
        ]);
        return Ok(vec![]);
    }
    linker.classes.load("[Ljava/security/cert/Certificate;")?;
    let array = linker.classes.reference_array().unwrap();
    field(class, 1, 0, code);
    code.extend([
        LocalTee(1),
        cast(array),
        ArrayLen,
        LocalSet(2),
        literal("Private key entry and certificate chain with ", linker),
        LocalGet(2),
        Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        literal(" elements:\r\n", linker),
        Call(linker.concatenate_strings(3)),
        LocalSet(3),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(4),
        LocalGet(2),
        I32GeU,
        BrIf(1),
        LocalGet(3),
        LocalGet(1),
        cast(array),
        LocalGet(4),
        ArrayGet(array),
        Call(linker.object_to_string()?),
        literal("\r\n", linker),
        Call(linker.concatenate_strings(3)),
        LocalSet(3),
        LocalGet(4),
        I32Const(1),
        I32Add,
        LocalSet(4),
        Br(0),
        End,
        End,
        LocalGet(3),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32])
}
