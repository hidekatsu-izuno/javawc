//! HttpRetryException carries the non-replayable response status and location.

use super::*;
use crate::wasm::bytecode::documents::cast;

const RESPONSE: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
const LOCATION: u32 = RESPONSE + 1;
pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[ValType::I32, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor(bool),
    Response,
    Location,
    Reason,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", "(Ljava/lang/String;I)V", Self::Constructor(false)),
        (
            "<init>",
            "(Ljava/lang/String;ILjava/lang/String;)V",
            Self::Constructor(true),
        ),
        ("responseCode", "()I", Self::Response),
        ("getLocation", "()Ljava/lang/String;", Self::Location),
        ("getReason", "()Ljava/lang/String;", Self::Reason),
    ];

    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS.iter().find_map(|&(method, signature, op)| {
            ((name, descriptor) == (method, signature)).then_some(op)
        })
    }

    pub(super) fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let throwable = linker.classes.load_builtin(Builtin::Throwable);
        match self {
            Self::Constructor(location) => initialize(
                class,
                throwable,
                0,
                W::LocalGet(1),
                W::LocalGet(2),
                if location {
                    W::LocalGet(3)
                } else {
                    W::RefNull(NULL_REF)
                },
                &mut code,
            ),
            Self::Response => field(class, RESPONSE, 0, &mut code),
            Self::Location => field(class, LOCATION, 0, &mut code),
            Self::Reason => field(throwable, exceptions::DETAIL_FIELD, 0, &mut code),
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}

fn initialize(
    class: u32,
    throwable: u32,
    local: u32,
    message: W<'static>,
    response: W<'static>,
    location: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    for (owner, field_index, value) in [
        (throwable, exceptions::DETAIL_FIELD, message),
        (class, RESPONSE, response),
        (class, LOCATION, location),
    ] {
        code.extend([
            W::LocalGet(local),
            cast(owner),
            value,
            W::StructSet {
                struct_type_index: owner,
                field_index,
            },
        ]);
    }
}

pub(super) fn throw<R: Read + Seek>(
    message: &str,
    status: u32,
    location: W<'static>,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(Builtin::HttpRetryException);
    let throwable = linker.classes.load_builtin(Builtin::Throwable);
    let message = concat::word(message, linker);
    code.extend([W::StructNewDefault(class), W::LocalSet(scratch)]);
    initialize(
        class,
        throwable,
        scratch,
        W::Call(message),
        W::LocalGet(status),
        location,
        code,
    );
    code.extend([W::LocalGet(scratch), W::Throw(TAG)]);
}
