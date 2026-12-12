//! Per-registration availability across servlet initialization and dispatch.
use super::*;
use wasm_encoder::HeapType;

pub(super) struct Plan {
    until: u32,
    exception: u32,
    permanent: u32,
    seconds: u32,
    now: u32,
    retry: u32,
    message: u32,
    permanent_message: u32,
    date_header: u32,
    send_error: u32,
}

impl Plan {
    pub(super) fn new<R: Read + Seek>(name: &str, linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            until: linker.global(Value::Long),
            exception: linker
                .classes
                .load_builtin(Builtin::Servlet(Class::Unavailable)),
            permanent: emit::virtual_method(
                OBJECT,
                Class::Unavailable,
                "isPermanent",
                "()Z",
                linker,
            )?,
            seconds: emit::virtual_method(
                OBJECT,
                Class::Unavailable,
                "getUnavailableSeconds",
                "()I",
                linker,
            )?,
            now: linker.import(Import::SystemTime),
            retry: text("Retry-After", linker),
            message: text(
                &format!("Servlet [{name}] is currently unavailable"),
                linker,
            ),
            permanent_message: text(&format!("Servlet [{name}] is not available"), linker),
            date_header: emit::virtual_method(
                OBJECT,
                Class::HttpResponse,
                "setDateHeader",
                "(Ljava/lang/String;J)V",
                linker,
            )?,
            send_error: emit::virtual_method(
                OBJECT,
                Class::HttpResponse,
                "sendError",
                "(ILjava/lang/String;)V",
                linker,
            )?,
        })
    }

    pub(super) fn check(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(self.until),
            W::I64Eqz,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::GlobalGet(self.until),
            W::I32Const(0),
            W::Call(self.now),
            W::I64GtS,
            W::If(BlockType::Empty),
        ]);
        // Tomcat excludes unavailable registrations from subsequent request mapping.
        code.extend([
            W::LocalGet(3),
            W::I32Const(404),
            W::RefNull(NULL_REF),
            W::Call(self.send_error),
        ]);
        code.extend([
            W::Return,
            W::End,
            W::I64Const(0),
            W::GlobalSet(self.until),
            W::End,
        ]);
    }

    pub(super) fn record(&self, caught: u32, seconds: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalTee(caught),
            W::RefTestNonNull(HeapType::Concrete(self.exception)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(caught),
            W::Throw(TAG),
            W::End,
            W::LocalGet(caught),
            W::Call(self.permanent),
            W::If(BlockType::Result(ValType::I64)),
            W::I64Const(i64::MAX),
            W::Else,
            W::I32Const(0),
            W::Call(self.now),
            W::LocalGet(caught),
            W::Call(self.seconds),
            W::LocalTee(seconds),
            // Tomcat retries after one minute if the duration is unknown.
            W::I32Const(60),
            W::LocalGet(seconds),
            W::I32Const(0),
            W::I32GtS,
            W::Select,
            W::I64ExtendI32S,
            W::I64Const(1000),
            W::I64Mul,
            W::I64Add,
            W::End,
            W::GlobalSet(self.until),
        ]);
    }

    pub(super) fn respond(&self, code: &mut Vec<W<'static>>) {
        const RESPONSE: u32 = 3;
        code.extend([
            W::GlobalGet(self.until),
            W::I64Const(i64::MAX),
            W::I64Eq,
            W::If(BlockType::Empty),
            W::LocalGet(RESPONSE),
            W::I32Const(404),
            W::Call(self.permanent_message),
            W::Call(self.send_error),
            W::Else,
            W::LocalGet(RESPONSE),
            W::Call(self.retry),
            W::GlobalGet(self.until),
            W::Call(self.date_header),
            W::LocalGet(RESPONSE),
            W::I32Const(503),
            W::Call(self.message),
            W::Call(self.send_error),
            W::End,
        ]);
    }

    pub(super) fn unload(&self, instance: u32, destroy: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(self.until),
            W::I64Const(i64::MAX),
            W::I64Eq,
            W::GlobalGet(instance),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::GlobalGet(instance),
            W::RefNull(NULL_REF),
            W::GlobalSet(instance),
            W::Call(destroy),
            W::End,
        ]);
    }
}
