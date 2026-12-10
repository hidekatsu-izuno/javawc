//! Management of a deployment's linked and runtime-defined classes.

use super::*;

const CONTRACT: &str = "()Ljava/lang/management/ClassLoadingMXBean;";
const BEAN: Builtin = Builtin::Language(LanguageClass::Management(Class::ClassLoadingBean));

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    Abstract,
    Count {
        kind: i32,
        linked: bool,
        narrow: bool,
    },
    Verbose(bool),
    ObjectName,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Factory, "getClassLoadingMXBean", CONTRACT) => Self::Factory,
        (ClassLoadingContract, "getLoadedClassCount", "()I") => Self::Abstract,
        (ClassLoadingContract, "getTotalLoadedClassCount" | "getUnloadedClassCount", "()J") => Self::Abstract,
        (ClassLoadingContract, "isVerbose", "()Z") => Self::Abstract,
        (ClassLoadingContract, "setVerbose", "(Z)V") => Self::Abstract,
        (ClassLoadingBean, "getLoadedClassCount", "()I") =>
            Self::Count { kind: metrics::CLASS_LOADING_ACTIVE, linked: true, narrow: true },
        (ClassLoadingBean, "getTotalLoadedClassCount", "()J") =>
            Self::Count { kind: metrics::CLASS_LOADING_TOTAL, linked: true, narrow: false },
        (ClassLoadingBean, "getUnloadedClassCount", "()J") =>
            Self::Count { kind: metrics::CLASS_LOADING_UNLOADED, linked: false, narrow: false },
        (ClassLoadingBean, "isVerbose", "()Z") => Self::Verbose(false),
        (ClassLoadingBean, "setVerbose", "(Z)V") => Self::Verbose(true),
        (ClassLoadingBean, "getObjectName", OBJECT_NAME) => Self::ObjectName,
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
                let bean = linker.object_constant(FACTORY, "classLoading").index;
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
            Self::Count {
                kind,
                linked,
                narrow,
            } => {
                code.extend([
                    W::I32Const(kind),
                    W::I32Const(0),
                    W::Call(linker.import(Import::ClassLoadingMetric)),
                ]);
                if linked {
                    code.extend([W::Call(linker.linked_class_count()), W::I64Add]);
                }
                if narrow {
                    code.push(W::I32WrapI64);
                }
            }
            Self::Verbose(set) => {
                code.extend(if set {
                    [
                        W::I32Const(metrics::CLASS_LOADING_SET_VERBOSE),
                        W::LocalGet(1),
                    ]
                } else {
                    [W::I32Const(metrics::CLASS_LOADING_VERBOSE), W::I32Const(0)]
                });
                code.extend([
                    W::Call(linker.import(Import::ClassLoadingMetric)),
                    if set { W::Drop } else { W::I32WrapI64 },
                ]);
            }
            Self::ObjectName => object_name::known("java.lang:type=ClassLoading", linker, code)?,
        }
        Ok(Vec::new())
    }
}
