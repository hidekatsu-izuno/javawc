//! Management of the archive's Wasmtime compilation backend.

use super::*;

const CONTRACT: &str = "()Ljava/lang/management/CompilationMXBean;";
const BEAN: Builtin = Builtin::Language(LanguageClass::Management(Class::CompilationBean));

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    Abstract,
    Name,
    Supported,
    Time,
    ObjectName,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Factory, "getCompilationMXBean", CONTRACT) => Self::Factory,
        (CompilationContract, "getName", STRING) => Self::Abstract,
        (CompilationContract, "isCompilationTimeMonitoringSupported", "()Z") => Self::Abstract,
        (CompilationContract, "getTotalCompilationTime", "()J") => Self::Abstract,
        (CompilationBean, "getName", STRING) => Self::Name,
        (CompilationBean, "isCompilationTimeMonitoringSupported", "()Z") => Self::Supported,
        (CompilationBean, "getTotalCompilationTime", "()J") => Self::Time,
        (CompilationBean, "getObjectName", OBJECT_NAME) => Self::ObjectName,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory => STATIC,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Factory => {
                let bean = linker.object_constant(FACTORY, "compilation").index;
                code.extend([
                    W::GlobalGet(bean),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(linker.builtin_instance(BEAN)),
                    W::GlobalSet(bean),
                    W::End,
                    W::GlobalGet(bean),
                ]);
            }
            Self::Abstract => code.push(W::Unreachable),
            Self::Name => code.push(W::Call(word("Wasmtime Cranelift", linker))),
            Self::Supported => code.push(W::I32Const(1)),
            Self::Time => measure(
                Import::RuntimeManagementMetric,
                metrics::RUNTIME_COMPILATION_TIME,
                linker,
                code,
            ),
            Self::ObjectName => object_name::known("java.lang:type=Compilation", linker, code)?,
        }
        Ok(Vec::new())
    }
}
