mod agent;
mod alternate;
pub(super) use agent::Agent;
pub(super) mod boot;
mod lookup;
pub(super) use lookup::{MainLookup, lookup_main, missing_constructor_type};

use std::{
    fmt::Write,
    io::{Read, Seek},
};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::Import;

use super::{
    Body, Signature, concat,
    documents::{field, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{DispatchTarget, Linker},
    signature_resolution::LookupDepth,
    stack_trace, threads,
};

pub(super) const MAIN_DESCRIPTOR: &str = "([Ljava/lang/String;)V";

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Launch {
    Run(Entry),
    Dynamic {
        name: u32,
        boot: bool,
    },
    Diagnostic(u32),
    InvalidBootName(u32),
    AbstractInstance {
        initialize: u32,
        name: u32,
    },
    Unresolved {
        binary_name: u32,
        dependency: Option<u32>,
        signature_loader: Option<u8>,
        definitions: exceptions::DefinitionTrace,
    },
    Missing {
        class: u32,
        args: bool,
    },
    Instance {
        initialize: u32,
        args: bool,
    },
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) struct Entry {
    pub initial: u32,
    pub boot: bool,
    pub args: bool,
    pub discard_result: bool,
    pub main: DispatchTarget,
    pub initialize: u32,
    pub receiver: Option<(u32, u32)>,
}

// LauncherHelper rejects invalid entry points before the VM enters main.
// Keep these diagnostics separate from Java uncaught-exception dispatch.
pub(super) enum Failure<'a> {
    Load(&'a str),
    Definition(
        exceptions::DefinitionError,
        &'a str,
        exceptions::DefinitionTrace,
    ),
    Signature(
        &'a super::signature_resolution::SignatureFailure,
        LookupDepth,
    ),
    Missing,
    NotStatic,
    ReturnType,
    Instance(InstanceError),
}

pub(super) enum InstanceError {
    Constructor,
    Abstract,
    Inner,
}

impl InstanceError {
    // The name inserted between fragments belongs to the main method's
    // declaring class, which a custom loader may only reveal at runtime.
    fn fragments(self) -> &'static [&'static str] {
        match self {
            Self::Constructor => &[
                "Error: no non-private zero argument constructor found in class ",
                "\nremove private from existing constructor or define as:\n   public ",
                "()\n",
            ],
            Self::Abstract => &[
                "Error: abstract class ",
                " can not be instantiated\nplease use a concrete class\n",
            ],
            Self::Inner => &[
                "Error: non-static inner class ",
                " constructor can not be invoked \nmake inner class static or move inner class out to separate source file\n",
            ],
        }
    }
}

// Reuse the loader frames used by runtime linkage failures. Launch errors
// are rendered before a Java main frame or uncaught handler exists.
fn java8_frame(
    text: &mut String,
    frame: &crate::wasm::archive_runtime::stack_trace::PlatformFrame,
) {
    write!(text, "\n\tat {}.{}(", frame.class, frame.method).unwrap();
    if frame.line == -2 {
        text.push_str("Native Method)");
    } else if let Some(file) = &frame.file {
        write!(text, "{file}:{})", frame.line).unwrap();
    } else {
        text.push_str("Unknown Source)");
    }
}

fn java8_definitions(text: &mut String, trace: exceptions::DefinitionTrace) -> usize {
    let depth = (trace.application + trace.system) as usize;
    if depth == 0 {
        return 0;
    }
    let frames = super::resource::delegation::system_definition_frames(8);
    for _ in 0..depth {
        for frame in &frames {
            java8_frame(text, frame);
        }
        text.push_str("\n\tat java.lang.ClassLoader.loadClass(ClassLoader.java:351)");
    }
    depth * (frames.len() + 1)
}

fn java8_lookup(text: &mut String, depth: LookupDepth) -> usize {
    text.push_str("\n\tat java.lang.Class.getDeclaredMethods0(Native Method)");
    text.push_str("\n\tat java.lang.Class.privateGetDeclaredMethods(Class.java:2701)");
    let lines = std::iter::once(3048)
        .chain(std::iter::repeat_n(3066, depth.interfaces))
        .chain(std::iter::repeat_n(3058, depth.parents));
    for line in lines {
        write!(
            text,
            "\n\tat java.lang.Class.privateGetMethodRecursive(Class.java:{line})"
        )
        .unwrap();
        text.push_str("\n\tat java.lang.Class.getMethod0(Class.java:3018)");
    }
    text.push_str("\n\tat java.lang.Class.getMethod(Class.java:1784)");
    text.push_str("\n\tat sun.launcher.LauncherHelper.validateMainClass(LauncherHelper.java:670)");
    text.push_str("\n\tat sun.launcher.LauncherHelper.checkAndLoadMain(LauncherHelper.java:652)");
    7 + 2 * (depth.interfaces + depth.parents)
}

impl Failure<'_> {
    pub(super) fn launch<R: Read + Seek>(self, class: &str, linker: &mut Linker<R>) -> Launch {
        let name = class.replace('/', ".");
        let signature = "define the main method as:\n   public static void main(String[] args)";
        let module = linker.classes.archive_modules().get(&0).map(|m| &m.name);
        let release = linker.classes.target_release();
        let module_load_error = |module: &str, cause: &str| {
            let prefix = if release >= 25 { "Caused by: " } else { "\t" };
            format!("Unable to load main class {name} in module {module}\n{prefix}{cause}")
        };
        let text = match self {
            Self::Signature(failure, depth) => {
                let detail = &failure.detail;
                let kind = failure.definitions.direct;
                let error = kind
                    .map_or(
                        Builtin::NoClassDefFoundError,
                        exceptions::DefinitionError::builtin,
                    )
                    .name()
                    .replace('/', ".");
                if let Some(module) = module {
                    // Java 25 uses the module load diagnostic for reflective
                    // lookup, passing the exception class alone as its cause.
                    if release >= 25 {
                        module_load_error(module, &error)
                    } else {
                        format!(
                            "Unable to initialize main class {name} in module {module}\nCaused by: {error}: {detail}"
                        )
                    }
                } else if release == 8 {
                    let mut message = format!(
                        "A JNI error has occurred, please check your installation and try again\nException in thread \"main\" {error}: {detail}"
                    );
                    let frames = java8_definitions(&mut message, failure.definitions)
                        + java8_lookup(&mut message, depth);
                    if kind.is_none() {
                        message.push_str("\nCaused by: java.lang.ClassNotFoundException: ");
                        message.push_str(&super::signature_resolution::missing_binary_name(detail));
                        use super::resource::{SYSTEM, delegation::Step};
                        for frame in Step::Absent(SYSTEM).frames(8) {
                            java8_frame(&mut message, &frame);
                        }
                        write!(message, "\n\t... {frames} more").unwrap();
                    }
                    message
                } else {
                    format!("Unable to initialize main class {name}\nCaused by: {error}: {detail}")
                }
            }
            Self::Definition(kind, detail, trace) => {
                let error = kind.builtin().name().replace('/', ".");
                if let Some(module) = module {
                    module_load_error(module, &format!("{error}: {detail}"))
                } else if release == 8 {
                    let mut message = format!(
                        "A JNI error has occurred, please check your installation and try again\nException in thread \"main\" {error}: {detail}"
                    );
                    java8_definitions(&mut message, trace);
                    message.push_str("\n\tat sun.launcher.LauncherHelper.checkAndLoadMain(LauncherHelper.java:621)");
                    message
                } else {
                    format!(
                        "LinkageError occurred while loading main class {name}\n\t{error}: {detail}"
                    )
                }
            }
            Self::Load(missing) if let Some(module) = module => {
                if missing == class {
                    format!("Could not find or load main class {name} in module {module}")
                } else {
                    module_load_error(
                        module,
                        &format!("java.lang.NoClassDefFoundError: {missing}"),
                    )
                }
            }
            Self::Load(missing) => {
                let mut text = format!("Could not find or load main class {name}");
                if linker.classes.target_release() > 8 {
                    let cause = if missing == class {
                        format!("ClassNotFoundException: {name}")
                    } else {
                        format!("NoClassDefFoundError: {missing}")
                    };
                    text.push_str(&format!("\nCaused by: java.lang.{cause}"));
                }
                text
            }
            Self::Missing => format!(
                "Main method not found in class {name}, please {signature}\nor a JavaFX application class must extend javafx.application.Application"
            ),
            Self::NotStatic => {
                format!("Main method is not static in class {name}, please {signature}")
            }
            Self::ReturnType => format!(
                "Main method must return a value of type void in class {name}, please \n{signature}"
            ),
            Self::Instance(error) => {
                return Launch::Diagnostic(concat::word(&error.fragments().join(&name), linker));
            }
        };
        Launch::Diagnostic(concat::word(&format!("Error: {text}\n"), linker))
    }
}

pub(super) fn signature() -> Signature {
    Signature {
        params: Vec::new(),
        result: None,
    }
}

pub(super) fn emit<R: Read + Seek>(
    launch: Launch,
    status: u32,
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = Vec::new();
    if let Launch::Diagnostic(text) = launch {
        code.extend([W::I32Const(2), W::Call(text), W::LocalSet(0)]);
        field(linker.runtime_string(), 0, 0, &mut code);
        code.extend([
            W::RefCastNullable(super::arrays::ARRAY_HEAP),
            W::I32Const(0),
            W::Call(linker.import(Import::PrintText)),
            W::I32Const(1),
            W::GlobalSet(status),
            W::End,
        ]);
        return Ok(Body::new([PAYLOAD], code));
    }
    linker.catch_type(None)?;
    exceptions::open_catch(&mut code);
    let mut locals = Vec::new();
    let mut invoke = None;
    if let Launch::Run(entry) = launch {
        let (initialize, main) = if entry.boot {
            (
                linker.boot_phase(launch, boot::Phase::Initialize),
                DispatchTarget::Method(linker.boot_phase(launch, boot::Phase::Invoke)),
            )
        } else {
            (entry.initialize, entry.main)
        };
        let custom = if entry.boot {
            linker.classes.boot_class_loader().is_some()
        } else {
            linker.classes.system_loader().is_some()
        };
        if custom {
            let name = linker.classes.binary_name(entry.initial);
            locals = alternate::dispatch(
                &name,
                entry.boot,
                Some(entry.initial),
                status,
                linker,
                &mut code,
            )?;
        }
        code.push(W::Call(initialize));
        if let Some((class, constructor)) = entry.receiver {
            code.extend([
                W::StructNewDefault(class),
                W::LocalTee(0),
                W::Call(constructor),
                W::LocalGet(0),
            ]);
        }
        if entry.args {
            command_arguments(linker, &mut code)?;
            if !custom {
                locals = vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32];
            }
        } else if entry.receiver.is_some() && !custom {
            locals.push(PAYLOAD);
        }
        let entered = locals.len() as u32;
        locals.push(ValType::I32);
        code.extend([W::I32Const(1), W::LocalSet(entered)]);
        if let Some(display) = linker.browser.filter(|d| d.applet) {
            display.prepare_applet(linker, &mut code)?;
        }
        main.emit(&mut code);
        if !entry.boot && entry.discard_result {
            code.push(W::Drop);
        }
        if let Some(display) = linker.browser {
            display.run(linker, &mut code)?;
        }
        invoke = Some((entry.boot, entered));
    } else if let Launch::Dynamic { name, boot } = launch {
        let binary = String::from_utf16(linker.literal_units(name).expect("entry name literal"))?;
        locals = alternate::dispatch(&binary, boot, None, status, linker, &mut code)?;
        if !boot {
            invoke = Some((false, locals.len() as u32));
            locals.push(ValType::I32);
        }
    } else if let Launch::AbstractInstance { initialize, name } = launch {
        // Java 21 preview checks instantiability only after initialization.
        code.push(W::Call(initialize));
        exceptions::throw_new_with_message(
            linker.exception(Builtin::InstantiationException),
            W::Call(name),
            &mut code,
        );
        locals.push(ValType::I32);
        invoke = Some((false, 0));
    } else {
        // Reflection checks the receiver after class initialization. Lookup
        // failures and receiver checks both happen outside the invoked body.
        if let Launch::Instance { .. } = launch {
            code.push(W::Call(linker.boot_phase(launch, boot::Phase::Initialize)));
        }
        code.push(W::Call(linker.boot_phase(launch, boot::Phase::Reject)));
    }
    code.push(W::Return);
    exceptions::close_catch(&mut code);
    let exception = locals.len() as u32;
    locals.push(PAYLOAD);
    code.push(W::LocalSet(exception));
    let current = exception + 1;
    locals.extend([PAYLOAD; 2]);
    code.extend([W::Call(linker.current_thread()), W::LocalSet(current)]);
    let scratch = current + 1;
    if let Some((boot, entered)) = invoke {
        if boot {
            // The Boot launcher is already executing when Start-Class initializes.
            // Method.invoke wraps only exceptions from the invoked method itself.
            code.extend([W::LocalGet(entered), W::If(BlockType::Empty)]);
            code.extend([
                W::LocalGet(exception),
                W::Call(linker.boot_phase(launch, boot::Phase::Wrap)),
                W::LocalSet(exception),
                W::End,
            ]);
        } else {
            code.extend([W::LocalGet(entered), W::I32Eqz, W::If(BlockType::Empty)]);
            describe_launch_error(exception, current, scratch, linker, &mut code)?;
            code.extend([W::I32Const(1), W::GlobalSet(status), W::Return, W::End]);
        }
    }
    threads::dispatch_uncaught(exception, current, scratch, linker, &mut code)?;
    code.extend([W::I32Const(1), W::GlobalSet(status), W::End]);
    Ok(Body::new(locals, code))
}

fn describe_launch_error<R: Read + Seek>(
    exception: u32,
    current: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Before main, the launcher describes a pending exception directly.
    // An initializer or constructor may already have installed a handler.
    let thread = linker.classes.load_builtin(Builtin::Thread);
    code.extend([
        W::I32Const(2),
        W::Call(concat::word("Exception in thread \"", linker)),
    ]);
    field(thread, threads::NAME, current, code);
    code.extend([
        W::Call(concat::word("\" ", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(scratch),
    ]);
    field(linker.runtime_string(), 0, scratch, code);
    code.extend([
        W::RefCastNullable(super::arrays::ARRAY_HEAP),
        W::I32Const(0),
        W::Call(linker.import(Import::PrintText)),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(exception),
        W::Call(virtual_call(
            Builtin::Throwable,
            "printStackTrace",
            "()V",
            linker,
        )?),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::Drop, W::End]);
    Ok(())
}

fn command_arguments<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let array = linker.classes.load("[Ljava/lang/String;")?;
    let chars = linker.classes.load("[C")?;
    let (args, text, count, index) = (1, 2, 3, 4);
    code.extend([
        W::Call(linker.import(Import::ArgumentCount)),
        W::LocalTee(count),
        W::ArrayNewDefault(array),
        W::LocalSet(args),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(index),
        W::LocalGet(index),
        W::Call(linker.import(Import::ArgumentLength)),
        W::ArrayNewDefault(chars),
        W::LocalTee(text),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(linker.import(Import::ReadArgument)),
        W::LocalGet(args),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::LocalGet(index),
        W::LocalGet(text),
        W::StructNew(string),
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(args),
    ]);
    Ok(())
}
