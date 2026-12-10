//! Platform thread CPU metrics from the native scheduler clock.

use super::*;
use crate::wasm::archive_runtime::management::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Supported,
    Enabled,
    SetEnabled,
    Time { user: bool, current: bool },
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ThreadContract | ThreadBean, "isThreadCpuTimeSupported" | "isCurrentThreadCpuTimeSupported", "()Z") =>
            if class == ThreadContract { Self::Abstract } else { Self::Supported },
        (ThreadContract | ThreadBean, "isThreadCpuTimeEnabled", "()Z") =>
            if class == ThreadContract { Self::Abstract } else { Self::Enabled },
        (ThreadContract | ThreadBean, "setThreadCpuTimeEnabled", "(Z)V") =>
            if class == ThreadContract { Self::Abstract } else { Self::SetEnabled },
        (ThreadContract | ThreadBean, "getThreadCpuTime" | "getThreadUserTime", "(J)J") =>
            if class == ThreadContract { Self::Abstract } else { Self::Time { user: name == "getThreadUserTime", current: false } },
        (ThreadContract | ThreadBean, "getCurrentThreadCpuTime" | "getCurrentThreadUserTime", "()J") =>
            if class == ThreadContract { Self::Abstract } else { Self::Time { user: name == "getCurrentThreadUserTime", current: true } },
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let metric = linker.import(Import::ThreadCpuMetric);
        match self {
            Self::Abstract => unreachable!("abstract ThreadMXBean method"),
            Self::Supported => code.extend([
                W::I32Const(THREAD_CPU_SUPPORTED),
                W::I64Const(0),
                W::Call(metric),
                W::I32WrapI64,
            ]),
            Self::Enabled | Self::SetEnabled => {
                require_support(
                    metric,
                    "Thread CPU time measurement is not supported",
                    linker,
                    code,
                );
                if matches!(self, Self::Enabled) {
                    code.extend([
                        W::I32Const(THREAD_CPU_ENABLED),
                        W::I64Const(0),
                        W::Call(metric),
                        W::I32WrapI64,
                    ]);
                } else {
                    code.extend([
                        W::I32Const(THREAD_CPU_SET_ENABLED),
                        W::LocalGet(1),
                        W::I64ExtendI32U,
                        W::Call(metric),
                        W::Drop,
                    ]);
                }
            }
            Self::Time { user, current } => return time(metric, user, current, linker, code),
        }
        Ok(Vec::new())
    }
}

fn time<R: Read + Seek>(
    metric: u32,
    user: bool,
    current: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ID: u32 = 1;
    const CURSOR: u32 = 2;
    const CANDIDATE: u32 = 3;
    let thread = linker.classes.load_builtin(THREAD);
    linker.import(Import::ThreadCpuSchedule);
    let (locals, candidate, unsupported) = if current {
        (
            vec![PAYLOAD],
            1,
            "Current thread CPU time measurement is not supported.",
        )
    } else {
        validate_id(ID, CURSOR, linker, code)?;
        (
            vec![PAYLOAD, PAYLOAD],
            CANDIDATE,
            "Thread CPU time measurement is not supported.",
        )
    };
    require_support(metric, unsupported, linker, code);
    code.extend([
        W::I32Const(THREAD_CPU_ENABLED),
        W::I64Const(0),
        W::Call(metric),
        W::I64Eqz,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
    ]);
    if current {
        code.extend([W::Call(linker.current_thread()), W::LocalSet(candidate)]);
        threads::platform_alive(thread, candidate, linker, code);
        code.push(W::I32Eqz);
    } else {
        lookup_thread(ID, CURSOR, candidate, linker, code);
        code.extend([W::LocalGet(candidate), W::RefIsNull]);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::Return,
        W::End,
        W::I32Const(if user {
            THREAD_CPU_USER
        } else {
            THREAD_CPU_TOTAL
        }),
    ]);
    field(thread, threads::ID, candidate, code);
    code.push(W::Call(metric));
    Ok(locals)
}

fn require_support<R: Read + Seek>(
    metric: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(THREAD_CPU_SUPPORTED),
        W::I64Const(0),
        W::Call(metric),
        W::I64Eqz,
        W::If(BlockType::Empty),
    ]);
    let message = word(message, linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::UnsupportedOperationException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}
