//! Member-class reflection follows the declaring class's loader.

use std::collections::BTreeMap;

use super::*;
use crate::wasm::dynamic_class::PUBLIC_DECLARING_CLASS;

const CLASSES: &str = "()[Ljava/lang/Class;";

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    class: u32,
    public: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let result = linker.classes.load("[Ljava/lang/Class;")?;
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))]);
    if public {
        let declared = virtual_call(Builtin::Class, "getDeclaredClasses", CLASSES, linker)?;
        code.extend([
            W::I32Const(0),
            W::ArrayNewDefault(result),
            W::RefFunc(declared),
            W::Call(linker.import(Import::ReadPublicMemberClasses)),
        ]);
        return Ok(());
    }

    let chars = linker.classes.load("[C")?;
    let loader = linker.builtin_instance(Builtin::ClassLoader);
    let get_loader = virtual_call(
        Builtin::Class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let [names, access, cache] = linker.member_class_helpers();
    // The linker translates this mirror ID to the image-local index used by the name table.
    code.extend(field(class, 0, CLASS_ID));
    code.extend([
        W::Call(names),
        W::RefCastNonNull(ARRAY_HEAP),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(result),
        W::LocalGet(0),
        W::Call(get_loader),
        W::RefCastNullable(HeapType::Concrete(loader)),
        W::RefFunc(linker.load_verification_class()),
        W::RefFunc(access),
        W::RefFunc(cache),
        W::Call(linker.import(Import::ReadDeclaredMemberClasses)),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn builtin_names<R: Read + Seek>(
    classes: &mut Classes<R>,
) -> BTreeMap<u32, Vec<&'static str>> {
    let release = classes.target_release();
    let mut names = BTreeMap::<u32, Vec<_>>::new();
    // A shared Class mirror can enter an auxiliary image that did not reference
    // its Java type when that image was compiled.
    for member in Builtin::all().filter(|member| member.since() <= release) {
        let Some((outer, simple)) = member.name().rsplit_once('$') else {
            continue;
        };
        if !simple.starts_with(|c: char| !c.is_ascii_digit()) {
            continue;
        }
        let Some(owner) = Builtin::by_name(outer).filter(|owner| owner.since() <= release) else {
            continue;
        };
        let owner = classes.load_builtin(owner);
        if !classes.system_type_available(owner) {
            continue;
        }
        let nested = classes.load_builtin(member);
        if classes.system_type_available(nested) {
            let names = names.entry(owner).or_default();
            if !names.contains(&member.name()) {
                names.push(member.name());
            }
        }
    }
    names
}

pub(in crate::wasm::bytecode) fn names_table(refs: u32, rows: &BTreeMap<u32, Vec<u32>>) -> Body {
    let mut code = Vec::new();
    for (&id, names) in rows.iter().filter(|(_, names)| !names.is_empty()) {
        code.extend([
            W::LocalGet(0),
            W::I32Const(id as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(names.iter().copied().map(W::Call));
        code.extend([
            W::ArrayNewFixed {
                array_type_index: refs,
                array_size: names.len() as u32,
            },
            W::Return,
            W::End,
        ]);
    }
    code.extend([W::I32Const(0), W::ArrayNewDefault(refs), W::End]);
    Body::new([], code)
}

pub(in crate::wasm::bytecode) fn check_access<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let mut code = vec![W::Block(BlockType::Empty), W::Loop(BlockType::Empty)];
    code.extend(field(class, 1, COMPONENT));
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
    ]);
    code.extend(field(class, 1, FLAGS));
    code.extend([
        W::I32Const(i32::from(PUBLIC)),
        W::I32And,
        W::I32Const(i32::from(PUBLIC) | PUBLIC_DECLARING_CLASS),
        W::I32Mul,
        W::RefNull(NULL_REF),
        W::Call(linker.check_defined_member_access()),
    ]);
    if linker.classes.target_release() >= 9 {
        let read = virtual_call(
            Builtin::Language(super::super::super::language::Class::Module),
            "canRead",
            "(Ljava/lang/Module;)Z",
            linker,
        )?;
        code.push(W::If(BlockType::Result(ValType::I32)));
        code.extend(field(class, 0, super::super::lookup::MODULE));
        code.extend(field(class, 1, super::super::lookup::MODULE));
        code.extend([W::Call(read), W::Else, W::I32Const(0), W::End]);
    }
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.push(W::Call(concat::word("failed to access class ", linker)));
    code.extend(field(class, 1, NAME));
    code.extend([
        W::Call(concat),
        W::Call(concat::word(" from class ", linker)),
        W::Call(concat),
    ]);
    code.extend(field(class, 0, NAME));
    code.extend([W::Call(concat), W::LocalSet(2)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalAccessError),
        W::LocalGet(2),
        &mut code,
    );
    code.extend([W::End, W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(class); 2],
            result: None,
        },
        Body::new([PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) fn cache_error<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let throwable = linker.exception(Builtin::Throwable);
    let linkage = linker.exception(Builtin::LinkageError);
    let code = vec![
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(linkage)),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::RefNull(NULL_REF),
        W::End,
        W::End,
    ];
    (
        Signature {
            params: vec![Value::Ref(throwable), Value::Int],
            result: Some(Value::Ref(throwable)),
        },
        Body::new([], code),
    )
}
