//! Archive class-name lookup after class discovery has reached its fixed point.

use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

use super::super::reflection::executable_pages;
use super::{
    Body, ClassName, Definition, Import, Linker, PAYLOAD, Task, ValType, Value, W, exceptions,
    resource,
};
use wasm_encoder::{AbstractHeapType, BlockType, HeapType};

pub(super) fn finalize<R: Read + Seek>(linker: &mut Linker<R>, definitions: &mut Vec<Definition>) {
    let Some(&resolve) = linker.indices.get(&Task::ResolveClass) else {
        return;
    };
    let Definition::ResolveClass(signature, equals, hash, null, missing, unlinked) =
        &definitions[resolve as usize]
    else {
        unreachable!("class name lookup definition");
    };
    let signature = signature.clone();
    let (equals, hash, null, missing, unlinked) = (*equals, *hash, *null, *missing, *unlinked);
    // Only a genuine lookup miss goes through findClass. A present but
    // unloadable class has its own definition frames and loader exception.
    let mut absent = Vec::new();
    if let Some(&find) = linker.indices.get(&Task::AgentClassLookup) {
        absent.extend([
            W::Block(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(find),
            W::BrOnNull(0),
            W::Return,
            W::End,
        ]);
    }
    for scope in resource::delegation::archive_scopes(linker) {
        let function =
            linker.indices[&Task::LoaderStep(resource::delegation::Step::NotFound(scope))];
        absent.extend([
            W::LocalGet(1),
            W::I32Const(scope.into()),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(function),
            W::Return,
            W::End,
        ]);
    }
    exceptions::throw_new_with_message(missing, W::LocalGet(0), &mut absent);
    let mut buckets = BTreeMap::<u32, Vec<ClassName>>::new();
    for &entry in linker
        .class_names
        .values()
        .chain(&linker.unlinked_class_names)
    {
        buckets.entry(entry.hash).or_default().push(entry);
    }
    let buckets: Vec<_> = buckets.into_iter().collect();
    // Keep colliding names together and in their original loader order.
    let pages =
        executable_pages::ranges(buckets.iter().map(|(_, records)| 14 + records.len() * 25));

    let mut code = vec![W::LocalGet(0)];
    exceptions::check_nonnull(&mut code, 0, null);
    let mut locals = vec![ValType::I32];
    if let Some(&archive) = linker
        .indices
        .get(&Task::Import(Import::ResolveArchiveClassName))
    {
        // The context-free builtin adapter has no view of the application archive.
        let structure = HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Struct,
        };
        code.extend([
            W::RefCastNonNull(structure),
            W::LocalGet(1),
            W::Call(archive),
            W::LocalTee(3),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::Return,
            W::End,
            W::LocalGet(0),
        ]);
        locals.push(PAYLOAD);
    }
    code.extend([W::Call(hash), W::LocalSet(2)]);
    if pages.is_empty() {
        class_name_dispatch(&buckets, equals, unlinked, &mut code);
    } else {
        let mut page_signature = signature.clone();
        page_signature.params.push(Value::Int);
        for range in pages {
            let page = &buckets[range];
            let mut instructions = Vec::new();
            class_name_dispatch(page, equals, unlinked, &mut instructions);
            instructions.extend_from_slice(&absent);
            instructions.push(W::End);
            let mut body = Body::new([], instructions);
            body.compact();

            let function = linker.request(Task::ResolveClassPage(page[0].0));
            debug_assert_eq!(function as usize, definitions.len());
            definitions.push(Definition::Method(page_signature.clone(), body));
            code.extend([
                W::LocalGet(2),
                W::I32Const(page.last().expect("nonempty class name page").0 as i32),
                W::I32LeU,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(function),
                W::Return,
                W::End,
            ]);
        }
    }
    code.extend(absent);
    code.push(W::End);
    definitions[resolve as usize] = Definition::Method(signature, Body::new(locals, code));
}

fn class_name_dispatch(
    buckets: &[(u32, Vec<ClassName>)],
    equals: u32,
    unlinked: u32,
    code: &mut Vec<W<'static>>,
) {
    match buckets {
        [] => (),
        [(hash, records)] => {
            code.extend([
                W::LocalGet(2),
                W::I32Const(*hash as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            for entry in records {
                if entry.scope != 0 {
                    resource::loader_visibility(entry.scope, 1, code);
                    code.push(W::If(BlockType::Empty));
                }
                code.extend([
                    W::Call(entry.literal),
                    W::LocalGet(0),
                    W::Call(equals),
                    W::If(BlockType::Empty),
                ]);
                if let Some(mirror) = entry.mirror {
                    code.extend([W::Call(mirror), W::Return]);
                } else {
                    exceptions::throw_new_with_message(unlinked, W::LocalGet(0), code);
                }
                code.push(W::End);
                if entry.scope != 0 {
                    code.push(W::End);
                }
            }
            code.push(W::End);
        }
        _ => {
            let middle = buckets.len() / 2;
            code.extend([
                W::LocalGet(2),
                W::I32Const(buckets[middle].0 as i32),
                W::I32LtU,
                W::If(BlockType::Empty),
            ]);
            class_name_dispatch(&buckets[..middle], equals, unlinked, code);
            code.push(W::Else);
            class_name_dispatch(&buckets[middle..], equals, unlinked, code);
            code.push(W::End);
        }
    }
}
