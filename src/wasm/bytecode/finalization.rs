//! Registration at Object construction and delivery of discarded objects.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PRIVATE, STATIC},
    wasm::archive_runtime::Import,
};

use super::{
    Body,
    classes::{Classes, OBJECT},
    concat,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    threads::{self, scheduler},
};

pub(super) struct Registration {
    owner: u32,
    new_owner: u32,
    register: u32,
}

impl Registration {
    pub fn prepare<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            owner: linker.finalizer_owner(),
            new_owner: linker.import(Import::FinalizerOwner),
            register: linker.import(Import::FinalizerRegister),
        }
    }

    pub fn emit<R: Read + Seek>(&self, classes: &Classes<R>, start: Option<u32>) -> Body {
        let mut code = vec![W::Block(BlockType::Empty)];
        for class in 0..classes.count() {
            if finalizable(classes, class) {
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::BrIf(0),
                ]);
            }
        }
        code.extend([
            W::Return,
            W::End,
            W::GlobalGet(self.owner),
            W::I64Eqz,
            W::If(BlockType::Empty),
            W::Call(self.new_owner),
            W::GlobalSet(self.owner),
        ]);
        if let Some(start) = start {
            code.push(W::Call(start));
        }
        code.extend([
            W::End,
            W::GlobalGet(self.owner),
            W::LocalGet(0),
            W::RefAsNonNull,
            W::Call(self.register),
            W::End,
        ]);
        Body::new([], code)
    }
}

pub(super) fn needs_worker<R: Read + Seek>(classes: &Classes<R>) -> bool {
    (0..classes.count()).any(|class| finalizable(classes, class))
}

fn finalizable<R: Read + Seek>(classes: &Classes<R>, class: u32) -> bool {
    matches!(
        classes.builtin(class),
        Some(Builtin::Concurrent(super::concurrent::Class::Pool(
            super::concurrent::thread_pool::Kind::FinalizableSingle
        ))) | Some(Builtin::Concurrent(super::concurrent::Class::TimerReaper))
            if classes.target_release() < 21
    ) || !classes.is_interface(class)
        && classes.file(class).is_some_and(|file| {
            file.methods.iter().any(|method| {
                method.name == "finalize"
                    && method.descriptor == "()V"
                    && method.access & (PRIVATE | STATIC) == 0
            })
        })
}

pub(super) fn start<R: Read + Seek>(linker: &mut Linker<R>) -> Body {
    let thread = linker.builtin_instance(Builtin::Thread);
    let globals = linker.thread_globals();
    let entry = linker.thread_op(scheduler::Operation::RunFinalizers);
    let name = concat::word("Finalizer", linker);
    let group = linker.system_thread_group();
    let mut code = vec![
        W::GlobalGet(globals.current),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::GlobalGet(globals.identifiers),
        W::I64Const(1),
        W::I64Add,
        W::GlobalSet(globals.identifiers),
    ];
    code.extend(threads::daemon_fields(name, globals.identifiers, group, 8));
    code.extend([W::StructNew(thread), W::LocalSet(0)]);
    scheduler::spawn(0, entry, linker, &mut code);
    code.push(W::End);
    Body::new([PAYLOAD], code)
}

pub(super) fn run<R: Read + Seek>(thread: u32, linker: &mut Linker<R>) -> Result<Body> {
    let mut code = vec![
        W::GlobalGet(linker.thread_globals().current),
        W::LocalSet(0),
        W::Loop(BlockType::Empty),
    ];
    threads::store(thread, 0, threads::INTERRUPTED, W::I32Const(0), &mut code);
    threads::store(
        thread,
        0,
        threads::STATE,
        W::I32Const(threads::WAITING_FINALIZER),
        &mut code,
    );
    threads::contention::Event::Waited.start(0, linker, &mut code);
    code.push(W::Suspend(scheduler::PAUSE));
    threads::contention::Event::Waited.finish(0, linker, &mut code);
    super::documents::field(thread, threads::WAIT_TARGET, 0, &mut code);
    code.push(W::LocalSet(1));
    threads::store(
        thread,
        0,
        threads::WAIT_TARGET,
        W::RefNull(NULL_REF),
        &mut code,
    );
    invoke(1, linker, &mut code)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(Body::new([PAYLOAD; 2], code))
}

pub(super) fn drain<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let owner = linker.finalizer_owner();
    let poll = linker.import(Import::FinalizerPoll);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::GlobalGet(owner),
        W::Call(poll),
        W::LocalTee(local),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    invoke(local, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    Ok(vec![PAYLOAD])
}

fn invoke<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let target = MethodRef {
        class: "java/lang/Object".into(),
        name: "finalize".into(),
        descriptor: "()V".into(),
    };
    let finalize = linker.virtual_call(OBJECT, &target, false)?.0;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(local), W::Call(finalize), W::Br(2)]);
    exceptions::close_catch(code);
    // Java discards an exception thrown by a finalizer and continues the queue.
    code.extend([W::Drop, W::End]);
    Ok(())
}
