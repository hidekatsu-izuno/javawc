//! Class loader calls that remain distinct Java frames during delegation.
use super::*;
use crate::wasm::archive_runtime::stack_trace::PlatformFrame;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Step {
    Parent,
    Find,
    NotFound(u8),
    Absent(u8),
}

impl Step {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let loader = linker.classes.load_builtin(Builtin::ClassLoader);
        let string = linker.runtime_string();
        let class = linker.builtin_instance(Builtin::Class);
        let mut code = vec![W::LocalGet(0)];
        let mut params = vec![Value::Ref(string)];
        match self {
            Self::Parent | Self::Find => {
                params.insert(0, Value::Ref(loader));
                code.push(W::LocalGet(1));
                let (method, desc) = if self == Self::Parent {
                    code.push(W::I32Const(0));
                    ("loadClass", "(Ljava/lang/String;Z)Ljava/lang/Class;")
                } else {
                    ("findClass", lookup::CALLER_DESCRIPTOR)
                };
                code.push(W::Call(loader_method(linker, loader, method, desc)?));
            }
            // A public loadClass call already supplies its own outer frame.
            Self::NotFound(_) | Self::Absent(_) => {
                code.clear();
                lookup::missing(0, linker, &mut code);
            }
        }
        code.push(W::End);
        Ok((
            Signature {
                params,
                result: Some(Value::Ref(class)),
            },
            Body::new([], code),
        ))
    }

    pub(in crate::wasm::bytecode) fn frames(self, release: u16) -> Vec<PlatformFrame> {
        let mut frames = Vec::new();
        let mut add = |class, method, lines| frames.push(frame(release, class, method, lines));
        match self {
            Self::Parent => add("java.lang.ClassLoader", "loadClass", [405, 581, 580, 544]),
            Self::Find => add("java.lang.ClassLoader", "loadClass", [418, 594, 593, 557]),
            Self::NotFound(scope) | Self::Absent(scope) => {
                if scope == PLATFORM || scope == SYSTEM {
                    if release == 8 {
                        add("java.net.URLClassLoader", "findClass", [387, 0, 0, 0]);
                        add("java.lang.ClassLoader", "loadClass", [418, 0, 0, 0]);
                        if scope == SYSTEM {
                            add(
                                "sun.misc.Launcher$AppClassLoader",
                                "loadClass",
                                [352, 0, 0, 0],
                            );
                        }
                    } else {
                        add(
                            "jdk.internal.loader.BuiltinClassLoader",
                            "loadClass",
                            [0, 581, 641, 580],
                        );
                        if scope == SYSTEM && release < 25 {
                            add(
                                "jdk.internal.loader.ClassLoaders$AppClassLoader",
                                "loadClass",
                                [0, 178, 188, 0],
                            );
                        }
                    }
                }
                if matches!(self, Self::Absent(_)) && scope != 0 {
                    add("java.lang.ClassLoader", "loadClass", PUBLIC_LOAD);
                }
            }
        }
        frames
    }
}

pub(in crate::wasm::bytecode) fn system_definition_frames(release: u16) -> Vec<PlatformFrame> {
    let mut frames = define_frames(release);
    if release == 8 {
        frames.extend(url_define_frames(release));
        frames.extend(Step::Find.frames(release));
    } else {
        let loader = "jdk.internal.loader.BuiltinClassLoader";
        for (method, lines) in [
            ("defineClass", [0, 800, 862, 776]),
            ("findClassOnClassPathOrNull", [0, 698, 760, 691]),
            ("loadClassOrNull", [0, 621, 681, 620]),
            ("loadClass", [0, 579, 639, 578]),
        ] {
            frames.push(frame(release, loader, method, lines));
        }
    }
    if release < 25 {
        let loader = if release == 8 {
            "sun.misc.Launcher$AppClassLoader"
        } else {
            "jdk.internal.loader.ClassLoaders$AppClassLoader"
        };
        frames.push(frame(release, loader, "loadClass", [352, 178, 188, 0]));
    }
    frames
}

const PUBLIC_LOAD: [i32; 4] = [351, 527, 526, 490];

pub(in crate::wasm::bytecode) fn define_frames(release: u16) -> Vec<PlatformFrame> {
    let mut native = frame(release, "java.lang.ClassLoader", "defineClass1", [-2; 4]);
    native.line = -2; // Native even in the stripped Java 17 image.
    vec![
        native,
        frame(
            release,
            "java.lang.ClassLoader",
            "defineClass",
            [756, 1022, 1027, 962],
        ),
        frame(
            release,
            "java.security.SecureClassLoader",
            "defineClass",
            [142, 174, 150, 144],
        ),
    ]
}

pub(in crate::wasm::bytecode) fn url_define_frames(release: u16) -> Vec<PlatformFrame> {
    let url = "java.net.URLClassLoader";
    let mut frames = vec![frame(release, url, "defineClass", [473, 555, 524, 454])];
    if release == 8 {
        frames.push(frame(release, url, "access$100", [74, 0, 0, 0]));
    }
    if release < 25 {
        let action = "java.net.URLClassLoader$1";
        frames.push(frame(release, action, "run", [369, 458, 427, 0]));
        frames.push(frame(release, action, "run", [363, 452, 421, 0]));
        frames.push(frame(
            release,
            "java.security.AccessController",
            "doPrivileged",
            [-2, -2, 714, 0],
        ));
    }
    frames.push(frame(release, url, "findClass", [362, 451, 420, 367]));
    frames
}

pub(in crate::wasm::bytecode) fn url_find_frame(release: u16) -> PlatformFrame {
    frame(
        release,
        "java.net.URLClassLoader",
        "findClass",
        [387, 476, 445, 377],
    )
}

pub(in crate::wasm::bytecode) fn method_frame(
    method: &MethodRef,
    release: u16,
) -> Option<PlatformFrame> {
    if method.descriptor != lookup::CALLER_DESCRIPTOR {
        return None;
    }
    if method.class == Builtin::UrlClassLoader.name() && method.name == "findClass" {
        return Some(url_find_frame(release));
    }
    if method.class != Builtin::ClassLoader.name() {
        return None;
    }
    let lines = match method.name.as_str() {
        "loadClass" => PUBLIC_LOAD,
        "findClass" => [523, 724, 733, 673],
        _ => return None,
    };
    Some(frame(release, "java.lang.ClassLoader", &method.name, lines))
}

// Source positions in the reference builds for 8, 11, 21 and 25.
// The Java 17 reference image omits the loader's source attributes.
fn frame(release: u16, class: &str, method: &str, lines: [i32; 4]) -> PlatformFrame {
    let line = match release {
        8 => lines[0],
        11 => lines[1],
        21 => lines[2],
        25 => lines[3],
        _ => -1,
    };
    let outer = class.rsplit('.').next().unwrap().split('$').next().unwrap();
    lookup::platform_frame(
        release,
        class,
        method,
        (line > 0).then(|| format!("{outer}.java")),
        line,
    )
}

pub(in crate::wasm::bytecode) fn archive_scopes<R: Read + Seek>(
    linker: &Linker<R>,
) -> impl Iterator<Item = u8> + use<R> {
    [SYSTEM, PLATFORM].into_iter().chain(
        linker
            .classes
            .separate_application_loader()
            .then_some(APPLICATION),
    )
}
