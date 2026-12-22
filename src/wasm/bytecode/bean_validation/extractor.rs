//! Service-loaded ValueExtractors call back synchronously. A receiver holds
//! the original validation context and dispatches to the linked constraint,
//! so even mutable elements are checked before extractValues resumes.
use super::super::exceptions;
use super::index::{CURRENT, RESULT, ROOT, ROOT_TYPE, TEMP};
use super::*;
use std::cell::RefCell;

pub(super) mod context;
pub(super) mod providers;
const RECEIVER: &str = "jakarta/validation/valueextraction/ValueExtractor$ValueReceiver";
const METHOD: &str =
    "(Ljava/lang/Object;Ljakarta/validation/valueextraction/ValueExtractor$ValueReceiver;)V";
const FRAME: u32 = 6;
const ID: u32 = 9;
const FAILED: u32 = 10;
pub(super) const NAME: u32 = 11;
pub(super) const POSITION: u32 = 12;
pub(super) const MODE: u32 = 13;
const VISITS: u32 = 14;
pub(super) const ORDINAL: u32 = 15;
const CAPTURED: [u32; 8] = [
    0,
    1,
    5,
    FRAME,
    RESULT,
    ROOT,
    ROOT_TYPE,
    sequence_default::REQUESTED,
];
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
];

#[derive(Default)]
pub(super) struct Extractors {
    pub(super) providers: Vec<providers::Provider>,
    pub(super) services: usize,
    callbacks: RefCell<Vec<Code>>,
}

pub(super) fn receiver(exec: bool) -> Class {
    if exec {
        ExecutableReceiver
    } else {
        BeanReceiver
    }
}
pub(super) fn interface() -> Builtin {
    Builtin::by_name(RECEIVER).unwrap()
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Mode {
    Value,
    Iterable,
    Indexed,
    Keyed,
}
pub(super) fn receive<R: Read + Seek>(
    mode: Mode,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let exec = l.classes.builtin(class) == Some(B(ExecutableReceiver));
    let store = |field_index| W::StructSet {
        struct_type_index: class,
        field_index,
    };
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        store(NAME),
        W::LocalGet(0),
        cast(class),
        W::I32Const(mode as i32),
        store(MODE),
        W::LocalGet(0),
        cast(class),
    ]);
    let value = match mode {
        Mode::Indexed => {
            c.extend([
                W::LocalGet(2),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    l,
                )?),
            ]);
            3
        }
        Mode::Keyed => {
            c.push(W::LocalGet(2));
            3
        }
        _ => {
            c.push(W::RefNull(NULL_REF));
            2
        }
    };
    c.push(store(POSITION));
    c.extend([W::LocalGet(0), cast(class)]);
    field(class, ORDINAL, 0, c);
    c.extend([W::I32Const(1), W::I32Add, store(ORDINAL)]);
    field(class, 0, 0, c);
    let (name, descriptor) = if exec {
        ("javawcInvoke", INVOKE_SCAN)
    } else {
        ("javawcCheck", SCAN)
    };
    c.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(value),
        W::RefNull(NULL_REF),
        W::LocalGet(0),
    ]);
    field(class, VISITS, 0, c);
    c.extend([
        W::Call(virtual_call_from(class, B(Engine), name, descriptor, l)?),
        W::Drop,
    ]);
    Ok(())
}

pub(super) struct Resume {
    outer: Code,
    slot: usize,
    receiver: u32,
}
impl Extractors {
    pub(super) fn services<R: Read + Seek>(&mut self, l: &mut Linker<R>) -> Result<()> {
        self.providers = providers::read(l)?.unwrap_or_default();
        self.services = self.providers.len();
        Ok(())
    }

    // A legacy @Valid on a wrapper can select one active
    // extractor. A class present in the archive need not be registered.
    pub(super) fn cascade<R: Read + Seek>(
        &self,
        ty: &str,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<usize>> {
        let Some(name) = ty.strip_prefix('L').and_then(|ty| ty.strip_suffix(';')) else {
            return Ok(Vec::new());
        };
        let candidates: Vec<_> = self
            .providers
            .iter()
            .enumerate()
            .filter(|(_, p)| p.container == name)
            .map(|(slot, _)| slot)
            .collect();
        if candidates.len() > 1 {
            let fixed = candidates
                .iter()
                .filter(|&&slot| slot < self.services)
                .count();
            c.push(W::I32Const(fixed as i32));
            for &slot in &candidates {
                if slot >= self.services {
                    Self::missing(slot, l, c)?;
                    c.extend([W::I32Eqz, W::I32Add]);
                }
            }
            c.extend([W::I32Const(1), W::I32GtU, W::If(EMPTY)]);
            throw(B(DeclarationException), l, c);
            c.push(W::End);
        }
        Ok(candidates)
    }

    pub(super) fn target(&self, slot: usize) -> (&str, Option<u8>) {
        let p = &self.providers[slot];
        (&p.container, p.argument)
    }

    fn missing<R: Read + Seek>(provider: usize, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
        let engine = l.builtin_instance(B(Engine));
        // An implementation merely present in the archive is not active.
        // Earlier snapshots may have no array, fewer service slots or a
        // null registration for the requested container.
        let array = l.classes.load("[Ljava/lang/Object;")?;
        c.extend([W::Block(BlockType::Result(ValType::I32)), W::I32Const(1)]);
        field(engine, 1, 0, c);
        c.extend([
            W::LocalTee(TEMP),
            W::RefIsNull,
            W::BrIf(0),
            W::LocalGet(TEMP),
            cast(array),
            W::ArrayLen,
            W::I32Const(provider as i32),
            W::I32LeU,
            W::BrIf(0),
            W::Drop,
            W::LocalGet(TEMP),
            cast(array),
            W::I32Const(provider as i32),
            W::ArrayGet(array),
            W::RefIsNull,
            W::End,
        ]);
        Ok(())
    }

    pub(super) fn find(&self, name: &str, arg: u8) -> Option<usize> {
        self.providers
            .iter()
            .position(|p| p.container == name && p.argument == Some(arg))
    }

    pub(super) fn unwrapping(
        &self,
        ty: &str,
        explicit: bool,
    ) -> std::result::Result<Option<(usize, &str)>, ()> {
        let Some(name) = ty.strip_prefix('L').and_then(|ty| ty.strip_suffix(';')) else {
            return Ok(None);
        };
        let mut found = None;
        for (i, p) in self.providers.iter().enumerate() {
            if p.container == name && (explicit || p.unwrap) {
                if found.is_some() {
                    return Err(());
                }
                found = Some((i, p.extracted.as_str()));
            }
        }
        Ok(found)
    }

    pub(super) fn start<R: Read + Seek>(
        &self,
        provider: usize,
        fallback: Option<Code>,
        exec: bool,
        layers: &[container::Layer],
        source: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Resume> {
        let receiver = l.builtin_instance(B(receiver(exec)));
        let state = l.builtin_instance(B(ExtractorState));
        let engine = l.builtin_instance(B(Engine));
        if provider >= self.services {
            Self::missing(provider, l, c)?;
            c.push(W::If(EMPTY));
            if let Some(body) = fallback {
                c.extend(body);
            } else {
                throw(B(DeclarationException), l, c);
            }
            c.push(W::Else);
        }
        let slot = self.callbacks.borrow().len();
        self.callbacks.borrow_mut().push(Vec::new());
        c.extend([W::LocalGet(CURRENT), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
        for local in CAPTURED {
            c.push(W::LocalGet(local));
        }
        c.push(W::RefNull(NULL_REF));
        for layer in layers {
            c.extend([
                W::LocalGet(layer.source),
                W::LocalGet(layer.key),
                W::LocalGet(layer.index),
                W::StructNew(state),
            ]);
        }
        c.extend([
            W::I32Const(slot as i32),
            W::I32Const(0),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::I32Const(0),
            W::LocalGet(visits::CACHE),
            W::I32Const(0),
            W::StructNew(receiver),
            W::LocalSet(source),
            W::Block(EMPTY),
        ]);
        exceptions::open_catch(c);
        field(engine, 1, 0, c);
        let array = l.classes.load("[Ljava/lang/Object;")?;
        let service = Builtin::by_name(providers::SERVICE).unwrap();
        c.extend([
            cast(array),
            W::I32Const(provider as i32),
            W::ArrayGet(array),
            W::LocalGet(CURRENT),
            W::LocalGet(source),
            W::Call(virtual_call(service, "extractValues", METHOD, l)?),
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        c.push(W::LocalTee(TEMP));
        let runtime = l.classes.load_builtin(Builtin::RuntimeException);
        l.type_test(runtime, c);
        c.extend([W::I32Eqz, W::LocalGet(TEMP)]);
        let error = l.classes.load_builtin(ERROR);
        l.type_test(error, c);
        c.extend([
            W::I32Or,
            W::If(EMPTY),
            W::LocalGet(TEMP),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
        c.extend(exceptions::new_throwable(
            l.exception(ERROR),
            W::LocalGet(TEMP),
            W::RefNull(NULL_REF),
            true,
        ));
        c.extend([
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(sequence_default::FAILED),
        ]);
        field(receiver, FAILED, source, c);
        c.extend([W::I32Or, W::LocalSet(sequence_default::FAILED), W::End]);
        if provider >= self.services {
            c.push(W::End);
        }
        let outer = std::mem::take(c);
        // Switch to the callback body, restoring only enclosing layer metadata.
        c.extend([W::LocalGet(3), W::LocalSet(source)]);
        if !layers.is_empty() {
            field(receiver, 8, 3, c);
            c.push(W::LocalSet(TEMP));
            for layer in layers.iter().rev() {
                for (i, local) in [
                    (1, layer.source),
                    (2, layer.key),
                    (3, layer.index),
                    (0, TEMP),
                ] {
                    field(state, i, TEMP, c);
                    c.push(W::LocalSet(local));
                }
            }
        }
        Ok(Resume {
            outer,
            slot,
            receiver,
        })
    }

    pub(super) fn finish(&self, resume: Resume, c: &mut Code) {
        let Resume {
            outer,
            slot,
            receiver,
        } = resume;
        c.extend([
            W::LocalGet(3),
            cast(receiver),
            W::LocalGet(sequence_default::FAILED),
            W::StructSet {
                struct_type_index: receiver,
                field_index: FAILED,
            },
            W::LocalGet(RESULT),
            W::Return,
        ]);
        self.callbacks.borrow_mut()[slot] = std::mem::replace(c, outer);
    }

    pub(super) fn dispatch<R: Read + Seek>(&self, exec: bool, l: &mut Linker<R>, c: &mut Code) {
        let callbacks = self.callbacks.take();
        if callbacks.is_empty() {
            return;
        }
        let receiver = l.builtin_instance(B(receiver(exec)));
        let ordinary = std::mem::take(c);
        c.push(W::LocalGet(FRAME));
        l.type_test(receiver, c);
        c.extend([
            W::If(EMPTY),
            W::LocalGet(FRAME),
            W::LocalSet(3),
            W::LocalGet(4),
            W::LocalSet(CURRENT),
        ]);
        for (i, local) in CAPTURED.into_iter().enumerate() {
            field(receiver, i as u32, 3, c);
            c.push(W::LocalSet(local));
        }
        field(receiver, FAILED, 3, c);
        c.push(W::LocalSet(sequence_default::FAILED));
        for (slot, body) in callbacks.into_iter().enumerate() {
            field(receiver, ID, 3, c);
            c.extend([W::I32Const(slot as i32), W::I32Eq, W::If(EMPTY)]);
            c.extend(body);
            c.push(W::End);
        }
        c.extend([W::Unreachable, W::End]);
        c.extend(ordinary);
    }
}

// The parent path node owns the printable suffix. Its child exposes the
// container class, argument, key and index through the public node API.
pub(super) fn location<R: Read + Seek>(
    receiver: u32,
    source: u32,
    container: u32,
    argument: Option<u8>,
    concat: u32,
    boxed: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    // Only the printable path carries the type variable. Node.getName()
    // and the numeric type argument index retain their original values.
    if let Some(argument) = argument
        && let Some(file) = l.classes.file(container)
        && let Some(sig) = file
            .signature
            .as_deref()
            .and_then(crate::java::classfile::signatures::class)
        && sig.parameters.len() > 1
        && let Some(parameter) = sig.parameters.get(argument as usize)
    {
        c.extend([
            W::Call(concat::word(&format!("<{}>", parameter.name), l)),
            W::Call(concat),
        ]);
    }
    field(receiver, MODE, source, c);
    c.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("[", l)),
    ]);
    field(receiver, POSITION, source, c);
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("", l)),
        W::Else,
    ]);
    field(receiver, POSITION, source, c);
    c.extend([
        W::Call(virtual_call(Builtin::Object, "toString", STRING, l)?),
        W::End,
        W::Call(concat),
        W::Call(concat::word("]", l)),
        W::Call(concat),
        W::Else,
        W::Call(concat::word("", l)),
        W::End,
        W::Call(concat),
    ]);
    for mode in [Mode::Indexed, Mode::Keyed] {
        field(receiver, MODE, source, c);
        c.extend([
            W::I32Const(mode as i32),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        field(receiver, POSITION, source, c);
        c.extend([W::Else, W::RefNull(NULL_REF), W::End]);
    }
    c.push(W::Call(l.class_mirror(container).1));
    if let Some(arg) = argument {
        c.extend([W::I32Const(arg as i32), W::Call(boxed)]);
    } else {
        c.push(W::RefNull(NULL_REF));
    }
    Ok(())
}
