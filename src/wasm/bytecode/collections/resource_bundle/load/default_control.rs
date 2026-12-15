//! Service selection for classpath ResourceBundle.getBundle overloads.
use super::*;
use crate::wasm::bytecode::services;

// One linked helper owns the ServiceLoader shared by all overloads. Eagerly
// instantiate the full provider list before asking the first provider for a
// control. The ServiceLoader retains these instances across clearCache calls.
pub(super) fn select<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    const ITER: u32 = 1;
    const SELECTED: u32 = 2;
    const TEMP: u32 = 3;
    let service = Builtin::Collections(BundleControlProvider);
    let ty = linker.classes.load_builtin(service);
    let loader = Builtin::Services(services::Class::Loader);
    let class = linker.builtin_instance(loader);
    let cache = linker.global(Value::Ref(class));
    let iterator = virtual_call(loader, "iterator", "()Ljava/util/Iterator;", linker)?;
    let iter = Builtin::Collections(Iterator);
    let more = virtual_call(iter, "hasNext", "()Z", linker)?;
    let next = virtual_call(iter, "next", "()Ljava/lang/Object;", linker)?;
    let select = virtual_call(
        service,
        "getControl",
        "(Ljava/lang/String;)Ljava/util/ResourceBundle$Control;",
        linker,
    )?;
    let mut code = vec![W::GlobalGet(cache), W::RefIsNull, W::If(BlockType::Empty)];
    if linker.classes.target_release() == 8 {
        code.push(W::Call(linker.class_mirror(ty).1));
        code.push(W::Call(crate::wasm::bytecode::instant::static_call(
            class,
            loader,
            "loadInstalled",
            "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
            linker,
        )?));
    } else {
        services::module_loader(ty, TEMP, linker, &mut code);
    }
    code.extend([
        W::LocalTee(TEMP),
        W::Call(iterator),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TEMP),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
        W::Call(iterator),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        W::LocalGet(BASE),
        W::Call(select),
        W::LocalTee(SELECTED),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(SELECTED),
        W::Return,
        W::End,
        W::End,
        W::RefNull(NULL_REF),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(linker.runtime_string())],
            result: Some(Value::Ref(
                linker
                    .classes
                    .load_builtin(Builtin::Collections(BundleControl)),
            )),
        },
        Body::new([PAYLOAD; 3], code),
    ))
}
