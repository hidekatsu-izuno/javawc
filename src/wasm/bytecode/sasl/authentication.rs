//! Jakarta Authentication message policies and key selection callbacks.
use super::*;

pub(in crate::wasm::bytecode) const STATUSES: &[&str] = &[
    "SUCCESS",
    "FAILURE",
    "SEND_SUCCESS",
    "SEND_FAILURE",
    "SEND_CONTINUE",
];

pub(in crate::wasm::bytecode) fn emit_status<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        literal(&format!("AuthStatus.{name}"), l),
        W::StructNew(ty(AuthStatus, l)),
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    match (m.owner, m.name) {
        (AuthStatus, "toString") => field(class, 0, 0, c),
        (AuthException, "<init>") => {
            // The cause-only overload calls LoginException() and then initCause,
            // leaving the detail message null even for a non-null cause.
            let message = m.desc.starts_with("(Ljava/lang/String;");
            if message {
                set(class, exceptions::DETAIL_FIELD, 1, c);
            }
            if m.desc.contains("Throwable;") {
                set(
                    class,
                    exceptions::CAUSE_FIELD,
                    if message { 2 } else { 1 },
                    c,
                );
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(exceptions::CAUSE_LOCKED),
                    store(class, exceptions::FLAGS_FIELD),
                ]);
            }
        }
        (ServerAuth | ClientAuth, "cleanSubject") => {}
        (ServerAuth, "secureResponse") | (ClientAuth, "validateResponse") => {
            let status = if m.owner == ServerAuth {
                "SEND_SUCCESS"
            } else {
                "SUCCESS"
            };
            c.push(W::GlobalGet(
                l.object_constant(Builtin::Sasl(AuthStatus), status).index,
            ));
        }
        (MessagePolicy, "<init>") => {
            c.extend([W::LocalGet(1), W::RefIsNull]);
            fail_if(
                Builtin::IllegalArgumentException,
                Some("invalid null targetPolicies"),
                l,
                c,
            );
            copy_first_argument(class, l, c);
            set(class, 1, 2, c);
        }
        (MessagePolicy, "getTargetPolicies") => {
            field(class, 0, 0, c);
            c.push(W::Call(l.object_clone()));
        }
        (TargetPolicy, "<init>") => {
            c.extend([W::LocalGet(2), W::RefIsNull]);
            fail_if(
                Builtin::IllegalArgumentException,
                Some("invalid null protectionPolicy"),
                l,
                c,
            );
            // Null and empty arrays both designate the whole message.
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::RefCastNonNull(wasm_encoder::RefType::ARRAYREF.heap_type),
                W::ArrayLen,
                W::If(BlockType::Empty),
            ]);
            copy_first_argument(class, l, c);
            c.extend([W::End, W::End]);
            set(class, 1, 2, c);
        }
        (SubjectKeyIDRequest, "<init>") => {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            copy_first_argument(class, l, c);
            c.push(W::End);
        }
        (DigestRequest | IssuerSerialNumRequest, "<init>") => {
            set(class, 0, 1, c);
            set(class, 1, 2, c);
        }
        (CertStoreCallback | TrustStoreCallback, "<init>") => {}
        (_, "<init>" | "setTrustStore" | "setCertStore") => set(class, 0, 1, c),
        (_, "setKey") => {
            set(class, 1, 1, c);
            if m.owner == PrivateKeyCallback {
                set(class, 2, 2, c);
            }
        }
        (_, "getChain") => field(class, 2, 0, c),
        (_, "isMandatory" | "getProtectionPolicy" | "getKey" | "getAlgorithm" | "getSerialNum") => {
            field(class, 1, 0, c)
        }
        (
            _,
            "getTargets" | "getRequest" | "getAlias" | "getIssuer" | "getSubjectKeyID"
            | "getDigest" | "getTrustStore" | "getCertStore",
        ) => field(class, 0, 0, c),
        _ => unreachable!("unexpected Authentication method {}", m.name),
    }
    vec![]
}

// Preserve the component class of covariant input arrays.
fn copy_first_argument<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::Call(l.object_clone()),
        store(class, 0),
    ]);
}
