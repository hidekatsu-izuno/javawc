//! Adapters for public method discovery over linked and runtime-defined classes.

use super::*;

const METHODS: &str = "()[Ljava/lang/reflect/Method;";

pub(in crate::wasm::bytecode) fn query<R: Read + Seek>(
    search: bool,
    public: bool,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let method = linker.builtin_instance(Builtin::Method);
    let methods = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let declared = if public {
        linker.declared_public_methods()
    } else {
        documents::virtual_call(Builtin::Class, "getDeclaredMethods", METHODS, linker)?
    };
    let superclass = documents::virtual_call(
        Builtin::Class,
        "getSuperclass",
        "()Ljava/lang/Class;",
        linker,
    )?;
    let interfaces = documents::virtual_call(
        Builtin::Class,
        "getInterfaces",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let mut code = vec![W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(class))];
    if search {
        code.extend(standard::text(1, string, chars));
        code.extend([W::LocalGet(2), W::RefCastNullable(ARRAY_HEAP)]);
    } else {
        code.extend([W::RefNull(ARRAY_HEAP), W::RefNull(ARRAY_HEAP)]);
    }
    let mut flags = i32::from(public);
    if public && linker.classes.target_release() == 8 {
        flags |= dynamic_class::JAVA8_PUBLIC_LOOKUP;
    }
    code.extend([
        W::I32Const(flags),
        W::I32Const(0),
        W::ArrayNewDefault(methods),
        W::RefFunc(declared),
        W::RefFunc(superclass),
        W::RefFunc(interfaces),
        W::RefFunc(linker.defined_method_metadata()),
        W::RefFunc(linker.class_assignable()),
        W::Call(linker.import(Import::QueryDefinedMethods)),
    ]);
    if search {
        code.extend([
            W::LocalSet(3),
            W::Drop,
            W::LocalGet(3),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(linker.reflect_missing_executable()),
            W::Unreachable,
            W::End,
            W::LocalGet(3),
            W::RefCastNonNull(HeapType::Concrete(method)),
        ]);
    } else {
        code.extend([W::Drop, W::RefCastNonNull(HeapType::Concrete(methods))]);
    }
    code.push(W::End);
    let mut params = vec![Value::Ref(class)];
    if search {
        params.extend([Value::Ref(string), Value::Ref(parameters)]);
    }
    Ok((
        Signature {
            params,
            result: Some(Value::Ref(if search { method } else { methods })),
        },
        Body::new(std::iter::repeat_n(PAYLOAD, usize::from(search)), code),
    ))
}

pub(in crate::wasm::bytecode) fn metadata<R: Read + Seek>(
    linker: &mut Linker<R>,
    linked: bool,
) -> Result<(Signature, Body)> {
    let method = linker.builtin_instance(Builtin::Method);
    let refs = linker.classes.load("[Ljava/lang/Object;")?;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let mut code = Vec::new();
    for (name, descriptor) in [
        ("getName", "()Ljava/lang/String;"),
        ("getParameterTypes", "()[Ljava/lang/Class;"),
        ("getReturnType", "()Ljava/lang/Class;"),
        if linked {
            ("getDeclaringClass", "()Ljava/lang/Class;")
        } else {
            ("getModifiers", "()I")
        },
    ] {
        let getter = if linked {
            // The callback runs in the image that owns the member table.
            linker.linked_reflection_accessor(
                crate::wasm::archive_runtime::method_metadata::Owner::Method,
                name,
                descriptor,
            )
        } else {
            documents::virtual_call(Builtin::Method, name, descriptor, linker)?
        };
        code.extend([W::LocalGet(0), W::Call(getter)]);
        if name == "getName" && !linked {
            code.extend([
                W::RefCastNonNull(HeapType::Concrete(string)),
                W::StructGet {
                    struct_type_index: string,
                    field_index: 0,
                },
                W::RefCastNonNull(HeapType::Concrete(chars)),
            ]);
        }
        if name == "getModifiers" {
            code.push(W::RefI31);
        }
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: refs,
            array_size: 4,
        },
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(method)],
            result: Some(Value::Ref(refs)),
        },
        Body::new([], code),
    ))
}
