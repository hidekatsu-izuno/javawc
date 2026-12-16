//! Generated RMI stubs need not be referenced by any bytecode instruction.
//! Retain matching archive constructors, then select by the actual declaring
//! class mirror so a subclass can reuse its superclass's stub.
use super::*;
use crate::wasm::bytecode::{collections::constructor, link::NULL_REF};

const INIT: &str = "(Ljava/rmi/server/RemoteRef;)V";

pub(super) fn select<R: Read + Seek>(
    class: u32,
    tmp: u32,
    force: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let reference = tmp + 12;
    let owner = tmp + 13;
    let result = tmp + 14;
    let cause = tmp + 8;
    let names = l.classes.classpath_class_names();
    let remote = l.classes.load_builtin(builtin(Remote));
    let base = l.classes.load_builtin(builtin(RemoteStub));
    // Util reads the system property once. The legacy overload always
    // requires the generated class, even when the property is set.
    server::init_flag(class, server::IGNORE, l, c)?;
    c.push(W::Block(BlockType::Empty));
    if !force {
        server::flag(server::IGNORE, l, c)?;
        c.push(W::BrIf(0));
    }
    for name in names.iter().filter(|s| s.ends_with("_Stub")) {
        let implementation = name.strip_suffix("_Stub").unwrap();
        if l.classes.bean_file(implementation).is_none() {
            continue;
        }
        let Ok(declaring) = l.classes.load(implementation) else {
            continue;
        };
        if !l.classes.is_assignable(declaring, remote) {
            continue;
        }
        let stub = l.classes.load(name)?;
        let binary = l.classes.binary_name(stub);
        c.extend([
            W::LocalGet(owner),
            W::Call(l.class_mirror(declaring).1),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        let public_ctor = l.classes.file(stub).is_some_and(|file| {
            file.methods
                .iter()
                .any(|m| m.name == "<init>" && m.descriptor == INIT && m.access & PUBLIC != 0)
        });
        let failure = if !public_ctor {
            Some((
                Builtin::NoSuchMethodException,
                "Stub class missing constructor: ",
            ))
        } else if l.classes.access(stub) & ABSTRACT != 0 {
            Some((
                Builtin::InstantiationException,
                "Can't create instance of stub class: ",
            ))
        } else if l.classes.access(stub) & PUBLIC == 0 {
            Some((
                Builtin::IllegalAccessException,
                "Stub class constructor not public: ",
            ))
        } else {
            None
        };
        if let Some((kind, message)) = failure {
            c.extend([W::StructNewDefault(l.exception(kind)), W::LocalSet(cause)]);
            fail(class, tmp, message, W::Call(word(&binary, l)), l, c)?;
        } else {
            l.reflect_allocate(stub)?;
            let init = l
                .construct(
                    class,
                    &MethodRef {
                        class: name.clone(),
                        name: "<init>".into(),
                        descriptor: INIT.into(),
                    },
                    stub,
                    stub,
                )?
                .context("RMI stub constructor")?;
            c.extend([
                W::Call(l.initialize(stub)),
                l.new_object(stub),
                W::LocalSet(result),
                W::Block(BlockType::Empty),
            ]);
            exceptions::open_catch(c);
            c.extend([
                W::LocalGet(result),
                W::LocalGet(reference),
                W::Call(init),
                W::Br(2),
            ]);
            exceptions::close_catch(c);
            c.push(W::LocalSet(cause));
            c.extend(exceptions::new_throwable(
                l.exception(Builtin::InvocationTargetException),
                W::LocalGet(cause),
                W::RefNull(NULL_REF),
                true,
            ));
            c.push(W::LocalSet(cause));
            fail(
                class,
                tmp,
                "Exception creating instance of stub class: ",
                W::Call(word(&binary, l)),
                l,
                c,
            )?;
            c.push(W::End);
            if !l.classes.is_assignable(stub, base) {
                c.extend([
                    W::StructNewDefault(l.exception(Builtin::ClassCastException)),
                    W::LocalSet(cause),
                ]);
                fail(
                    class,
                    tmp,
                    "Stub class not instance of RemoteStub: ",
                    W::Call(word(&binary, l)),
                    l,
                    c,
                )?;
            }
            attach_skeleton(class, implementation, reference, cause, l, c)?;
            c.push(W::Br(1));
        }
        c.push(W::End);
    }
    if force {
        let (ty, init) = constructor(class, Builtin::ClassNotFoundException, MESSAGE, l)?;
        c.extend([
            W::LocalGet(owner),
            W::Call(virtual_call(Builtin::Class, "getName", STR, l)?),
            W::Call(word("_Stub", l)),
            W::Call(l.concatenate_strings(2)),
            W::LocalSet(result),
            W::StructNewDefault(ty),
            W::LocalTee(cause),
            W::LocalGet(result),
            W::Call(init),
        ]);
        fail(
            class,
            tmp,
            "Stub class not found: ",
            W::LocalGet(result),
            l,
            c,
        )?;
    }
    c.push(W::End);
    Ok(())
}

fn fail<R: Read + Seek>(
    class: u32,
    tmp: u32,
    prefix: &str,
    name: W<'static>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = constructor(class, builtin(StubNotFoundException), NESTED, l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(tmp),
        W::Call(word(prefix, l)),
        name,
        W::Call(l.concatenate_strings(2)),
        W::LocalGet(tmp + 8),
        W::Call(init),
        W::LocalGet(tmp),
        W::Throw(exceptions::TAG),
    ]);
    Ok(())
}

// Modern generated stubs can operate without a skeleton. Defer the
// missing-skeleton error until an old-style client actually calls it.
fn attach_skeleton<R: Read + Seek>(
    class: u32,
    implementation: &str,
    reference: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let name = format!("{implementation}_Skel");
    let Some(file) = l.classes.bean_file(&name) else {
        return Ok(());
    };
    if file.access & (PUBLIC | ABSTRACT) != PUBLIC
        || !file
            .methods
            .iter()
            .any(|m| m.name == "<init>" && m.descriptor == EMPTY && m.access & PUBLIC != 0)
    {
        return Ok(());
    }
    let ty = l.classes.load(&name)?;
    let skeleton = l.classes.load_builtin(builtin(Skeleton));
    if !l.classes.is_assignable(ty, skeleton) {
        return Ok(());
    }
    let local = l.classes.load_builtin(builtin(LocalRef));
    l.reflect_allocate(ty)?;
    let init = l
        .construct(
            class,
            &MethodRef {
                class: name,
                name: "<init>".into(),
                descriptor: EMPTY.into(),
            },
            ty,
            ty,
        )?
        .context("RMI skeleton constructor")?;
    c.extend([
        W::Call(l.initialize(ty)),
        l.new_object(ty),
        W::LocalTee(tmp),
        W::Call(init),
        W::LocalGet(reference),
        cast(local),
        W::LocalGet(tmp),
        W::StructSet {
            struct_type_index: local,
            field_index: local_ref::SKELETON,
        },
    ]);
    Ok(())
}
