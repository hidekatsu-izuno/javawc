//! Manual request contexts use the Java thread identity, independent of the
//! Wasmtime host thread running the cooperative scheduler.
use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::threads};

pub(in crate::wasm::bytecode) fn thread<R: Read + Seek>(l: &mut Linker<R>) -> [W<'static>; 3] {
    let class = l.classes.load_builtin(Builtin::Thread);
    [
        W::Call(l.current_thread()),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: threads::ID,
        },
    ]
}

pub(super) fn emit<R: Read + Seek>(
    method: &str,
    l: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let activate = method == "activate";
    code.extend(thread(l));
    code.extend([
        W::LocalGet(0),
        W::I32Const(i32::from(activate)),
        W::Call(l.import(Import::ServletRequestControl)),
    ]);
    if !activate {
        code.extend([W::I32Eqz, W::If(E)]);
        throw(Builtin::ContextNotActiveException, l, &mut code);
        code.push(W::End);
    }
    code.push(W::End);
    Ok(Body::new([], code))
}
