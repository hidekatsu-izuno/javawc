//! The one-loader form has no loader name. The many-loader form names
//! each loader after the module it owns.
use super::*;
use anyhow::Context;

pub(super) fn create<R: Read + Seek>(
    parent: u32,
    name: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const LOADER: u32 = 24;
    let loader = l.builtin_instance(Builtin::LayerClassLoader);
    let base = l.classes.load_builtin(Builtin::SecureClassLoader);
    let constructor = MethodRef {
        class: Builtin::SecureClassLoader.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/lang/String;Ljava/lang/ClassLoader;)V".into(),
    };
    let init = l
        .construct(loader, &constructor, base, loader)?
        .context("missing named ClassLoader constructor")?;

    // Scope zero selects parent delegation, including bootstrap-only lookup
    // with a null parent. Keep the unnamed module and class caches per loader.
    c.extend([W::StructNewDefault(loader), W::LocalTee(LOADER)]);
    if let Some(module) = name {
        c.extend([
            W::Call(concat::word("Loader-", l)),
            W::LocalGet(module),
            W::Call(l.concatenate_strings(2)),
        ]);
    } else {
        c.push(W::RefNull(NULL_REF));
    }
    c.extend([W::LocalGet(parent), W::Call(init), W::LocalGet(LOADER)]);
    Ok(())
}
