//! A launcher-selected system loader delegates to the built-in application
//! loader. Keep that parent distinct from the loader returned to guest code.
use super::*;
use crate::wasm::bytecode::{concat::word, documents::virtual_call, instant::static_call};
use W::*;
const LOADER: Builtin = Builtin::ClassLoader;
const PROPERTY: &str = "java.system.class.loader";

fn slot<R: Read + Seek>(l: &mut Linker<R>) -> u32 {
    l.object_constant(LOADER, "customSystemLoader").index
}

pub(in crate::wasm::bytecode) fn getter<R: Read + Seek>(
    caller: u32,
    l: &mut Linker<R>,
) -> Result<u32> {
    if l.classes.system_loader().is_none() {
        return Ok(l.loader(SYSTEM));
    }
    static_call(
        caller,
        LOADER,
        "getSystemClassLoader",
        "()Ljava/lang/ClassLoader;",
        l,
    )
}

pub(super) fn get<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    if l.classes.system_loader().is_none() {
        // A dynamically linked image does not have the launch manifest.
        if l.classes.shared_builtin_state() && l.uses_runtime_modules() {
            let global = slot(l);
            c.extend([
                GlobalGet(global),
                RefIsNull,
                If(BlockType::Result(PAYLOAD)),
                Call(l.loader(SYSTEM)),
                Else,
                GlobalGet(global),
                End,
            ]);
        } else {
            c.push(Call(l.loader(SYSTEM)));
        }
        return;
    }
    let global = slot(l);
    c.extend([GlobalGet(global), RefIsNull, If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalStateException),
        Call(word(
            "getSystemClassLoader cannot be called during the system class loader instantiation",
            l,
        )),
        c,
    );
    c.extend([End, GlobalGet(global)]);
}

pub(in crate::wasm::bytecode) fn install<R: Read + Seek>(
    name: &str,
    tmp: u32,
    l: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let owner = l.classes.load_builtin(LOADER);
    let internal = name.replace('.', "/");
    let ty = l
        .classes
        .load(&internal)
        .with_context(|| format!("cannot load {PROPERTY}={name}"))?;
    anyhow::ensure!(
        l.classes.is_subclass(ty, owner),
        "{PROPERTY}={name} does not extend java.lang.ClassLoader"
    );
    anyhow::ensure!(
        !l.classes.separate_application_loader() || l.classes.launcher_class(&internal),
        "{PROPERTY}={name} must be visible to the outer launcher"
    );
    l.reflect_allocate(ty)?;
    let ctor = l
        .construct(
            owner,
            &MethodRef {
                class: internal,
                name: "<init>".into(),
                descriptor: "(Ljava/lang/ClassLoader;)V".into(),
            },
            ty,
            ty,
        )
        .with_context(|| format!("expected public {name}(ClassLoader) constructor"))?
        .context("missing system loader constructor")?;
    let global = slot(l);
    let mut code = vec![
        Call(word(PROPERTY, l)),
        Call(word(name, l)),
        Call(static_call(
            owner,
            Builtin::System,
            "setProperty",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            l,
        )?),
        Drop,
        Call(l.initialize(ty)),
        l.new_object(ty),
        LocalTee(tmp),
        Call(l.loader(SYSTEM)),
        Call(ctor),
        LocalGet(tmp),
        GlobalSet(global),
    ];
    set_context(LocalGet(tmp), l, &mut code)?;
    Ok(code)
}

pub(in crate::wasm::bytecode) fn set_context<R: Read + Seek>(
    loader: W<'static>,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        Call(l.current_thread()),
        loader,
        Call(virtual_call(
            Builtin::Thread,
            "setContextClassLoader",
            "(Ljava/lang/ClassLoader;)V",
            l,
        )?),
    ]);
    Ok(())
}

// Leave the actual mirror on the stack for launcher dispatch.
pub(in crate::wasm::bytecode) fn resolve<R: Read + Seek>(
    binary: &str,
    loader: Option<W<'static>>,
    l: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = l.classes.load_builtin(LOADER);
    let text = word(binary, l);
    code.extend([
        Call(text),
        I32Const(0),
        loader.unwrap_or_else(|| GlobalGet(slot(l))),
        Call(static_call(
            owner,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            l,
        )?),
    ]);
    Ok(())
}
