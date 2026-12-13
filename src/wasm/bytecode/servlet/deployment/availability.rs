//! Per-registration availability across servlet initialization and dispatch.
use super::*;
use wasm_encoder::HeapType;

// Static registrations have dedicated globals. Dynamic registrations share
// emitted code but store deadlines on their own registration objects.
#[derive(Clone, Copy)]
enum Storage {
    Global(u32),
    Registration {
        class: u32,
        prefix: u32,
        concat: u32,
    },
}
pub(super) const DISPATCH_ENTRY: u32 = 6;

pub(super) struct Plan {
    until: Storage,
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
        let until = Storage::Global(linker.global(Value::Long));
        Self::link(until, &format!("Servlet [{name}]"), linker)
    }

    pub(super) fn dynamic<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<Self> {
        let until = Storage::Registration {
            class,
            prefix: text("Servlet [", linker),
            concat: linker.concatenate_strings(3),
        };
        Self::link(until, "]", linker)
    }

    fn link<R: Read + Seek>(until: Storage, label: &str, linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            until,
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
            message: text(&format!("{label} is currently unavailable"), linker),
            permanent_message: text(&format!("{label} is not available"), linker),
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

    fn read(&self, code: &mut Vec<W<'static>>) {
        match self.until {
            Storage::Global(index) => code.push(W::GlobalGet(index)),
            Storage::Registration { class, .. } => code.extend(emit::get(
                class,
                registration::UNAVAILABLE_UNTIL,
                DISPATCH_ENTRY,
            )),
        }
    }

    // Emit the receiver before computing the deadline.
    fn target(&self, entry: u32, code: &mut Vec<W<'static>>) -> W<'static> {
        match self.until {
            Storage::Global(index) => W::GlobalSet(index),
            Storage::Registration { class, .. } => {
                code.extend([W::LocalGet(entry), emit::cast(class)]);
                emit::set(class, registration::UNAVAILABLE_UNTIL)
            }
        }
    }

    fn error_message(&self, message: u32, code: &mut Vec<W<'static>>) {
        match self.until {
            Storage::Global(_) => code.push(W::Call(message)),
            Storage::Registration {
                class,
                prefix,
                concat,
            } => {
                code.push(W::Call(prefix));
                code.extend(emit::get(class, 0, DISPATCH_ENTRY));
                code.extend([W::Call(message), W::Call(concat)]);
            }
        }
    }

    pub(super) fn is_permanent(&self, code: &mut Vec<W<'static>>) {
        self.read(code);
        code.extend([W::I64Const(i64::MAX), W::I64Eq]);
    }

    pub(super) fn check(&self, code: &mut Vec<W<'static>>) {
        self.read(code);
        code.extend([W::I64Eqz, W::I32Eqz, W::If(BlockType::Empty)]);
        self.read(code);
        code.extend([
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
        code.extend([W::Return, W::End]);
        let store = self.target(DISPATCH_ENTRY, code);
        code.extend([W::I64Const(0), store, W::End]);
    }

    pub(super) fn record(&self, entry: u32, caught: u32, seconds: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalTee(caught),
            W::RefTestNonNull(HeapType::Concrete(self.exception)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(caught),
            W::Throw(TAG),
            W::End,
        ]);
        let store = self.target(entry, code);
        code.extend([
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
            store,
        ]);
    }

    pub(super) fn respond(&self, code: &mut Vec<W<'static>>) {
        const RESPONSE: u32 = 3;
        self.is_permanent(code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(RESPONSE),
            W::I32Const(404),
        ]);
        self.error_message(self.permanent_message, code);
        code.extend([
            W::Call(self.send_error),
            W::Else,
            W::LocalGet(RESPONSE),
            W::Call(self.retry),
        ]);
        self.read(code);
        code.extend([
            W::Call(self.date_header),
            W::LocalGet(RESPONSE),
            W::I32Const(503),
        ]);
        self.error_message(self.message, code);
        code.extend([W::Call(self.send_error), W::End]);
    }

    pub(super) fn unload(
        &self,
        component: &super::GuestInstance,
        destroy: u32,
        local: u32,
        code: &mut Vec<W<'static>>,
    ) {
        let instance = component.global;
        self.is_permanent(code);
        code.extend([
            W::GlobalGet(instance),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::GlobalGet(instance),
            W::LocalTee(local),
            W::RefNull(NULL_REF),
            W::GlobalSet(instance),
            W::Call(destroy),
        ]);
        code.extend(component.lifecycle.pre_destroy(local));
        code.push(W::End);
    }
}
