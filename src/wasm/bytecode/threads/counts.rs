//! Platform-thread counts shared by the scheduler and its management bean.

use super::*;

#[derive(Clone, Copy)]
pub(super) struct Counters {
    live: u32,
    peak: u32,
    started: u32,
}

impl Counters {
    pub(super) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            live: linker.builtin_global("java/lang/Thread/live", Value::Int),
            peak: linker.builtin_global("java/lang/Thread/peak", Value::Int),
            started: linker.builtin_global("java/lang/Thread/started", Value::Long),
        }
    }

    pub(super) fn changed<R: Read + Seek>(
        self,
        thread: u32,
        starting: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let virtual_threads = linker.classes.target_release() >= 21;
        if virtual_threads {
            builder::is_virtual(thread, linker, code);
            code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        }
        code.extend([
            W::GlobalGet(self.live),
            W::I32Const(if starting { 1 } else { -1 }),
            W::I32Add,
            W::GlobalSet(self.live),
        ]);
        if starting {
            code.extend([
                W::GlobalGet(self.started),
                W::I64Const(1),
                W::I64Add,
                W::GlobalSet(self.started),
                W::GlobalGet(self.live),
                W::GlobalGet(self.peak),
                W::I32GtU,
                W::If(BlockType::Empty),
                W::GlobalGet(self.live),
                W::GlobalSet(self.peak),
                W::End,
            ]);
        }
        if virtual_threads {
            code.push(W::End);
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Query {
    Live,
    Daemon,
    Peak,
    TotalStarted,
    ResetPeak,
}

impl Query {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        let globals = linker.thread_globals();
        let counters = globals.counts;
        match self {
            Self::Live | Self::Peak => {
                let count = if matches!(self, Self::Live) {
                    counters.live
                } else {
                    counters.peak
                };
                // An entry point that does not use the scheduler runs on the
                // implicit main thread and has no scheduler start event.
                code.extend([
                    W::I32Const(1),
                    W::GlobalGet(count),
                    W::GlobalGet(counters.started),
                    W::I64Eqz,
                    W::Select,
                ]);
            }
            Self::Daemon => {
                // Every non-daemon thread is a platform thread.
                code.extend([
                    W::GlobalGet(counters.live),
                    W::GlobalGet(globals.foreground),
                    W::I32Sub,
                ]);
            }
            Self::TotalStarted => {
                code.extend([
                    W::I64Const(1),
                    W::GlobalGet(counters.started),
                    W::GlobalGet(counters.started),
                    W::I64Eqz,
                    W::Select,
                ]);
            }
            Self::ResetPeak => {
                code.extend([W::GlobalGet(counters.live), W::GlobalSet(counters.peak)]);
            }
        }
    }
}
