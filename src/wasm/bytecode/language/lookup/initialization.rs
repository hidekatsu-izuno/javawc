//! Separate Wasm calls preserve the Java frames for each failure site.
use super::*;
use crate::wasm::archive_runtime::stack_trace::PlatformFrame;
use crate::wasm::bytecode::{Body, Signature};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Step {
    Null,
    Primitive,
    Array,
    Access,
    Initialize,
    StaticVarHandle,
    UnreflectVarHandle,
}

pub(super) fn call<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(linker.lookup_initialization(Step::Null)),
        W::End,
    ]);
    for step in [Step::Primitive, Step::Array, Step::Access, Step::Initialize] {
        if step == Step::Access {
            code.push(W::LocalGet(0));
        }
        code.extend([W::LocalGet(1), W::Call(linker.lookup_initialization(step))]);
    }
    code.push(W::LocalGet(1));
}

impl Step {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let class = linker.classes.load_builtin(Builtin::Class);
        let mut params = vec![Value::Ref(class)];
        let mut locals = Vec::new();
        let mut code = Vec::new();
        match self {
            Self::Null => {
                params.clear();
                let param = if linker.classes.target_release() == 17 {
                    "<parameter1>"
                } else {
                    "targetClass"
                };
                let detail = format!(
                    "Cannot invoke \"java.lang.Class.isPrimitive()\" because \"{param}\" is null"
                );
                code.extend([
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::Call(concat::word(&detail, linker)),
                    W::I32Const(exceptions::IMPLICIT_NPE),
                    W::RefNull(NULL_REF),
                    W::StructNew(linker.exception(Builtin::NullPointerException)),
                    W::Throw(exceptions::TAG),
                ]);
            }
            Self::Primitive | Self::Array => {
                locals.push(PAYLOAD);
                reject_class_kind(0, 1, self == Self::Primitive, linker, &mut code)?;
            }
            Self::Access => {
                let lookup = linker.builtin_instance(BUILTIN);
                params.insert(0, Value::Ref(lookup));
                locals = super::super::var_handle::fields::policy::class_access(
                    lookup, 1, 3, linker, &mut code,
                )?;
            }
            Self::Initialize | Self::StaticVarHandle | Self::UnreflectVarHandle => {
                code.extend([W::LocalGet(0), W::Call(linker.initialize_mirror())]);
            }
        }
        code.push(W::End);
        Ok((
            Signature {
                params,
                result: None,
            },
            Body::new(locals, code),
        ))
    }

    pub(in crate::wasm::bytecode) fn frames(self, release: u16) -> Vec<PlatformFrame> {
        use resource::lookup::platform_frame;
        let line = |jdk21, jdk25| match release {
            21 => jdk21,
            25 => jdk25,
            _ => -1,
        };
        let lookup = "java.lang.invoke.MethodHandles$Lookup";
        let file = || (release >= 21).then(|| "MethodHandles.java".to_owned());
        let mut frames = Vec::new();
        let caller = match self {
            Self::Null => line(2901, 2738),
            Self::Primitive => line(2902, 2739),
            Self::Array => line(2904, 2741),
            Self::Access => {
                frames.push(platform_frame(
                    release,
                    lookup,
                    "makeAccessException",
                    file(),
                    line(2934, 2770),
                ));
                line(2907, 2744)
            }
            Self::StaticVarHandle | Self::UnreflectVarHandle => {
                let line = |eleven, twenty_one| match release {
                    11 => eleven,
                    21 => twenty_one,
                    _ => -1,
                };
                let mut add = |class: &str, method: &str, source: &str, number| {
                    frames.push(platform_frame(
                        release,
                        class,
                        method,
                        (release != 17).then(|| source.to_owned()),
                        number,
                    ));
                };
                let unsafe_class = "jdk.internal.misc.Unsafe";
                add(unsafe_class, "ensureClassInitialized0", "Unsafe.java", -2);
                add(
                    unsafe_class,
                    "ensureClassInitialized",
                    "Unsafe.java",
                    line(1042, 1160),
                );
                add(
                    "java.lang.invoke.VarHandles",
                    "makeFieldHandle",
                    "VarHandles.java",
                    line(92, 116),
                );
                add(
                    lookup,
                    "getFieldVarHandleCommon",
                    "MethodHandles.java",
                    line(2416, 4210),
                );
                if self == Self::UnreflectVarHandle {
                    add(
                        lookup,
                        "getFieldVarHandleNoSecurityManager",
                        "MethodHandles.java",
                        line(2382, 4176),
                    );
                    add(
                        lookup,
                        "unreflectVarHandle",
                        "MethodHandles.java",
                        line(1960, 3682),
                    );
                } else {
                    add(
                        lookup,
                        "getFieldVarHandle",
                        "MethodHandles.java",
                        line(2376, 4170),
                    );
                    add(
                        lookup,
                        "findStaticVarHandle",
                        "MethodHandles.java",
                        line(1640, 3344),
                    );
                }
                return frames;
            }
            Self::Initialize => {
                let class = "jdk.internal.misc.Unsafe";
                let source = (release >= 21).then(|| "Unsafe.java".to_owned());
                frames.push(platform_frame(
                    release,
                    class,
                    "ensureClassInitialized0",
                    source.clone(),
                    -2,
                ));
                frames.push(platform_frame(
                    release,
                    class,
                    "ensureClassInitialized",
                    source,
                    line(1160, 1169),
                ));
                line(2912, 2748)
            }
        };
        frames.push(platform_frame(
            release,
            lookup,
            "ensureInitialized",
            file(),
            caller,
        ));
        frames
    }
}
