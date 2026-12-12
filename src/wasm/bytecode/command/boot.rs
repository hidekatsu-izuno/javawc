//! Trace boundaries for the direct calls that replace Spring Boot's reflective launch.
use super::*;
use crate::java::classfile::ClassFile;
use crate::wasm::{
    archive_runtime::stack_trace::PlatformFrame,
    bytecode::{Value, classes::Classes, decode, resource},
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Phase {
    Initialize,
    Invoke,
    Wrap,
    Reject,
}

const LEGACY: &str = "org/springframework/boot/loader";

pub(in crate::wasm::bytecode) fn supports_no_args<R: Read + Seek>(
    classes: &mut Classes<R>,
) -> bool {
    let Some(name) = classes.boot_launcher() else {
        return true;
    };
    let Some((package, _)) = name.rsplit_once('/') else {
        return true;
    };
    let Some(base) = classes.launcher_file(&format!("{package}/Launcher")) else {
        return true;
    };
    // Earlier launchers look up main(String[]) directly or via MainMethodRunner.
    site(&base, "launch", "getMainMethod", 0).is_some()
        || (site(&base, "launch", "getDeclaredMethod", 0).is_none()
            && site(&base, "launch", "run", 0).is_none())
}

impl Phase {
    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        launch: Launch,
        linker: &mut Linker<R>,
    ) -> Result<(Signature, Body)> {
        let mut signature = super::signature();
        let mut code = Vec::new();
        match (self, launch) {
            (
                Self::Initialize,
                Launch::Run(Entry { initialize, .. }) | Launch::Instance { initialize, .. },
            ) => code.push(W::Call(initialize)),
            (
                Self::Reject,
                Launch::Unresolved {
                    binary_name,
                    dependency,
                },
            ) => {
                if dependency.is_some() {
                    exceptions::open_catch(&mut code);
                }
                let absent = resource::delegation::Step::Absent(linker.application_loader());
                code.extend([
                    W::Call(binary_name),
                    W::Call(linker.loader_step(absent)),
                    W::Unreachable,
                ]);
                if let Some(internal_name) = dependency {
                    // ClassLoader.defineClass translates the missing supertype
                    // into a linkage error and preserves the loader's exception.
                    exceptions::close_catch(&mut code);
                    code.extend(exceptions::new_throwable(
                        linker.exception(Builtin::NoClassDefFoundError),
                        W::Call(linker.stack_capture(stack_trace::Capture::Ensure)),
                        W::Call(internal_name),
                        true,
                    ));
                    code.push(W::Throw(exceptions::TAG));
                }
            }
            (Self::Reject, _) => {
                let (exception, message) = match launch {
                    Launch::Missing { class, args } => {
                        let name = linker.classes.name(class).replace('/', ".");
                        let params = if args { "[Ljava.lang.String;" } else { "" };
                        let message = format!("{name}.main({params})");
                        (
                            Builtin::NoSuchMethodException,
                            W::Call(concat::word(&message, linker)),
                        )
                    }
                    Launch::Instance { .. } => {
                        let message = if linker.classes.target_release() >= 21 {
                            W::Call(concat::word(
                                r#"Cannot invoke "Object.getClass()" because "o" is null"#,
                                linker,
                            ))
                        } else {
                            W::RefNull(super::super::link::NULL_REF)
                        };
                        (Builtin::NullPointerException, message)
                    }
                    _ => unreachable!("expected method selection failure"),
                };
                exceptions::throw_new_with_message(linker.exception(exception), message, &mut code);
            }
            (Self::Invoke, Launch::Run(launch)) => {
                if launch.args {
                    signature = linker.signature(MAIN_DESCRIPTOR)?;
                    code.push(W::LocalGet(0));
                }
                code.push(W::Call(launch.main));
                if launch.discard_result {
                    code.push(W::Drop);
                }
            }
            (Self::Wrap, Launch::Run(_)) => {
                let throwable = Value::Ref(linker.classes.load_builtin(Builtin::Throwable));
                signature.params.push(throwable);
                signature.result = Some(throwable);
                code.extend(exceptions::new_throwable(
                    linker.exception(Builtin::InvocationTargetException),
                    W::LocalGet(0),
                    W::RefNull(super::super::link::NULL_REF),
                    true,
                ));
                code.push(W::Call(linker.stack_capture(stack_trace::Capture::Ensure)));
            }
            _ => unreachable!("invalid Boot launch phase"),
        }
        code.push(W::End);
        Ok((signature, Body::new([], code)))
    }

    pub(in crate::wasm::bytecode) fn frames<R: Read + Seek>(
        self,
        target: Launch,
        classes: &mut Classes<R>,
    ) -> Vec<PlatformFrame> {
        let Some(launcher) = classes.boot_launcher() else {
            return vec![];
        };
        let Some(entry) = classes.launcher_file(&launcher) else {
            return vec![];
        };
        let Some((package, _)) = launcher.rsplit_once('/') else {
            return vec![];
        };
        let Some(base) = classes.launcher_file(&format!("{package}/Launcher")) else {
            return vec![];
        };
        let (Some(main), Some(launch)) = (
            site(&entry, "main", "launch", 0),
            site(&base, "launch", "launch", 0),
        ) else {
            return vec![];
        };
        let release = classes.target_release();
        let (mut frames, call, args) = match target {
            Launch::Diagnostic(_) | Launch::AbstractInstance { .. } => {
                unreachable!("ordinary JAR launch")
            }
            Launch::Unresolved { dependency, .. } => {
                let mut frames = Vec::new();
                if dependency.is_some() {
                    frames.extend(class_loading_frames(classes, true).unwrap_or_default());
                    frames.extend(
                        resource::delegation::Step::Absent(resource::APPLICATION).frames(release),
                    );
                }
                frames.extend(resource::lookup::lookup_frames(release, true));
                (frames, "forName", false)
            }
            Launch::Missing { args, .. } => {
                (self.reflection(release, true), "getDeclaredMethod", args)
            }
            Launch::Run(Entry { args, .. }) | Launch::Instance { args, .. } => {
                (self.reflection(release, false), "invoke", args)
            }
        };
        if let Some(run) = site(&base, "launch", "run", 0) {
            let Some(invoke) = classes
                .launcher_file(&format!("{package}/MainMethodRunner"))
                .and_then(|runner| site(&runner, "run", call, 0))
            else {
                return vec![];
            };
            frames.extend([invoke, run]);
        } else if matches!(target, Launch::Missing { .. }) {
            if let Some(lookup) = site(&base, "launch", "getMainMethod", 0) {
                frames.extend(site(&base, "getMainMethod", call, usize::from(!args)));
                frames.push(lookup);
            } else {
                frames.extend(site(&base, "launch", call, 0));
            }
        } else if let Some(invoke) = site(&base, "launch", call, usize::from(args))
            .or_else(|| site(&base, "launch", call, 0))
        {
            frames.push(invoke);
        } else {
            return vec![];
        }
        frames.extend([launch, main]);
        frames
    }

    fn reflection(self, release: u16, missing: bool) -> Vec<PlatformFrame> {
        let mut frames = vec![];
        let mut add = |class: &str, method: &str, line: i32| {
            let file =
                (release != 17).then(|| format!("{}.java", class.rsplit('.').next().unwrap()));
            frames.push(resource::lookup::platform_frame(
                release, class, method, file, line,
            ));
        };
        let method = "java.lang.reflect.Method";
        let line = |old, new| if release == 21 { old } else { new };
        match release {
            _ if missing => {
                add(
                    "java.lang.Class",
                    "getDeclaredMethod",
                    match release {
                        8 => 2130,
                        11 => 2475,
                        21 => 2848,
                        25 => 2422,
                        _ => -1,
                    },
                );
            }
            21 | 25 if self == Self::Reject => {
                let accessor = "jdk.internal.reflect.DirectMethodHandleAccessor";
                add(accessor, "checkReceiver", line(196, 197));
                add(accessor, "invoke", line(99, 100));
                add(method, "invoke", line(580, 565));
            }
            8 | 11 | 17 => {
                let package = if release == 8 {
                    "sun.reflect"
                } else {
                    "jdk.internal.reflect"
                };
                let native = format!("{package}.NativeMethodAccessorImpl");
                add(&native, "invoke0", -2);
                add(&native, "invoke", if release == 17 { -1 } else { 62 });
                add(
                    &format!("{package}.DelegatingMethodAccessorImpl"),
                    "invoke",
                    if release == 17 { -1 } else { 43 },
                );
                add(
                    method,
                    "invoke",
                    match release {
                        8 => 498,
                        11 => 566,
                        _ => -1,
                    },
                );
            }
            21 | 25 if self == Self::Initialize => {
                add("jdk.internal.misc.Unsafe", "ensureClassInitialized0", -2);
                add(
                    "jdk.internal.misc.Unsafe",
                    "ensureClassInitialized",
                    line(1160, 1169),
                );
                add(
                    "jdk.internal.reflect.MethodHandleAccessorFactory",
                    "ensureClassInitialized",
                    line(300, 341),
                );
                add(
                    "jdk.internal.reflect.MethodHandleAccessorFactory",
                    "newMethodAccessor",
                    line(71, 72),
                );
                add(
                    "jdk.internal.reflect.ReflectionFactory",
                    "newMethodAccessor",
                    line(159, 119),
                );
                add(method, "acquireMethodAccessor", line(726, 711));
                add(method, "invoke", line(577, 562));
            }
            21 | 25 => {
                add(
                    "jdk.internal.reflect.DirectMethodHandleAccessor",
                    "invoke",
                    if self == Self::Wrap {
                        line(118, 119)
                    } else {
                        line(103, 104)
                    },
                );
                add(method, "invoke", line(580, 565));
            }
            _ => {}
        }
        frames
    }
}

// Use the archive's actual call sites and line tables, without linking or
// initializing the loader classes. Stripped class files still supply names.
fn site(file: &ClassFile, method: &str, callee: &str, mut ordinal: usize) -> Option<PlatformFrame> {
    for member in file.methods.iter().filter(|m| m.name == method) {
        let Some(code) = &member.code else { continue };
        for (pc, op) in decode::instructions(file, &code.bytes).ok()? {
            let decode::Op::Call { method: target, .. } = op else {
                continue;
            };
            if target.name != callee {
                continue;
            }
            if ordinal != 0 {
                ordinal -= 1;
                continue;
            }
            let line = code
                .lines
                .iter()
                .filter(|(offset, _)| *offset <= pc)
                .max_by_key(|(offset, _)| *offset)
                .map_or(-1, |&(_, line)| i32::from(line));
            return Some(PlatformFrame {
                loader: Some("app".into()),
                class: file.name.replace('/', "."),
                method: method.into(),
                file: file.source_file.clone(),
                module: None,
                version: None,
                line,
            });
        }
    }
    None
}

pub(in crate::wasm::bytecode) fn loader_frames<R: Read + Seek>(
    classes: &mut Classes<R>,
) -> Option<Vec<PlatformFrame>> {
    class_loading_frames(classes, false)
}

fn class_loading_frames<R: Read + Seek>(
    classes: &mut Classes<R>,
    defining: bool,
) -> Option<Vec<PlatformFrame>> {
    let release = classes.target_release();
    let mut frames = Vec::new();
    if defining {
        frames.extend(resource::delegation::define_frames(release));
    }
    let url = || {
        if defining {
            resource::delegation::url_define_frames(release)
        } else {
            vec![resource::delegation::url_find_frame(release)]
        }
    };
    let delegation = || resource::delegation::Step::Find.frames(release);
    if let Some(legacy) = classes.launcher_file(&format!("{LEGACY}/LaunchedURLClassLoader")) {
        frames.extend(url());
        frames.extend(delegation());
        frames.push(site(&legacy, "loadClass", "loadClass", 1)?);
        return Some(frames);
    }
    let jar = classes
        .launcher_file("org/springframework/boot/loader/net/protocol/jar/JarUrlClassLoader")?;
    let launched =
        classes.launcher_file("org/springframework/boot/loader/launch/LaunchedClassLoader")?;
    // Boot 3 delegates findClass to URLClassLoader. Newer loaders can also
    // bypass it when all URLs refer to nested archives.
    let nested = classes.launcher_file(
        "org/springframework/boot/loader/net/protocol/jar/JarUrlClassLoader$NestedOnlyOptimizedLoader"
    );
    let has_jar_urls = classes
        .boot_paths()
        .ok()?
        .iter()
        .any(|path| !path.starts_with("@external/"));
    // Boot 4 has separate calls for nested-only, mixed and non-JAR URLs.
    // Boot 3 first handles non-JAR URLs, then URLs into nested archives.
    let optimized = nested.is_some() && has_jar_urls && !classes.has_external_boot_paths();
    let load_site = match (nested.is_some(), optimized, has_jar_urls) {
        (true, true, _) => 0,
        (true, false, true) => 1,
        (true, false, false) => 2,
        (false, _, has_jar_urls) => usize::from(has_jar_urls),
    };
    if let Some(file) = nested.filter(|_| optimized) {
        if defining {
            frames.push(site(&jar, "defineClass", "defineClass", 0)?);
            frames.push(site(&file, "defineClass", "defineClass", 0)?);
            frames.push(site(&file, "findClass", "defineClass", 0)?);
        } else {
            frames.push(site(&file, "findClass", "<init>", 0)?);
        }
    } else {
        frames.extend(url());
    }
    if let Some(find) = site(&jar, "findClass", "findClass", usize::from(!optimized)) {
        frames.push(find);
    }
    frames.extend(delegation());
    frames.push(site(&jar, "loadClass", "loadClass", load_site)?);
    frames.push(site(&launched, "loadClass", "loadClass", 0)?);
    Some(frames)
}
