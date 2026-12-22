//! Adapters for public method discovery over linked and runtime-defined classes.

use super::*;

// Hierarchy traversal stays in the runtime. Use the existing declared
// member lookup for one owner, including its class-loader checks. Only
// enumerate on a covariant result mismatch: reflection prefers the most
// specific return type, whereas invokespecial requires a full descriptor.
pub(in crate::wasm::bytecode) fn special_declaration<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let methods = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let argument = |index| {
        [
            W::LocalGet(1),
            W::RefCastNonNull(HeapType::Concrete(objects)),
            W::I32Const(index),
            W::ArrayGet(objects),
        ]
    };
    let mut code = Vec::new();
    exceptions::open_catch(&mut code);
    code.push(W::LocalGet(0));
    code.extend(argument(1));
    code.extend(argument(2));
    code.extend([
        W::Call(linker.scoped_method_lookup(false)),
        W::LocalTee(2),
        W::Call(documents::virtual_call(
            Builtin::Method,
            "getReturnType",
            "()Ljava/lang/Class;",
            linker,
        )?),
    ]);
    code.extend(argument(0));
    code.extend([
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::ArrayNewFixed {
            array_type_index: methods,
            array_size: 1,
        },
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(linker.scoped_declared_methods(false)),
        W::Return,
    ]);
    exceptions::close_catch(&mut code);
    code.extend([
        W::LocalTee(2),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::NoSuchMethodException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Throw(exceptions::TAG),
        W::End,
        W::I32Const(0),
        W::ArrayNewDefault(methods),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(class), Value::Ref(objects)],
            result: Some(Value::Ref(methods)),
        },
        Body::new([PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) enum Search {
    Reflection,
    Special,
    Launcher,
}

pub(in crate::wasm::bytecode) fn query<R: Read + Seek>(
    search: bool,
    public: bool,
    mode: Search,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let parameters = linker.classes.load("[Ljava/lang/Class;")?;
    let method = linker.builtin_instance(Builtin::Method);
    let methods = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let special = matches!(mode, Search::Special);
    let declared = if special {
        linker.special_declaration()
    } else {
        linker.scoped_declared_methods(public)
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
    // Bit zero traverses the hierarchy. The declaration callback separately
    // controls visibility, so the Java 25 launcher can search all declarations
    // without widening Class.getDeclaredMethod.
    let mut flags = i32::from(public || matches!(mode, Search::Launcher));
    if public && linker.classes.target_release() == 8 {
        flags |= dynamic_class::JAVA8_PUBLIC_LOOKUP;
    }
    if special {
        code.extend([
            W::I32Const(dynamic_class::SPECIAL_LOOKUP | dynamic_class::FILTER_DECLARATIONS),
            W::LocalGet(3),
            W::LocalGet(1),
            W::LocalGet(2),
            W::ArrayNewFixed {
                array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
                array_size: 3,
            },
        ]);
    } else {
        code.extend([
            W::I32Const(flags),
            W::I32Const(0),
            W::ArrayNewDefault(methods),
        ]);
    }
    code.extend([
        W::RefFunc(declared),
        W::RefFunc(superclass),
        W::RefFunc(interfaces),
        W::RefFunc(linker.defined_method_metadata()),
        W::RefFunc(linker.class_assignable()),
        W::Call(linker.import(Import::QueryDefinedMethods)),
    ]);
    if search {
        let found = if special { 4 } else { 3 };
        code.push(W::LocalSet(found));
        if special {
            // Keep both the reflected declaration and the owner of the
            // conflict stub. Neither may be changed on the cached mirror.
            code.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(found),
                W::LocalGet(0),
                W::ArrayNewFixed {
                    array_type_index: linker.classes.load("[Ljava/lang/Object;")?,
                    array_size: 2,
                },
                W::Return,
                W::End,
            ]);
        } else {
            code.push(W::Drop);
        }
        code.extend([
            W::LocalGet(found),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(linker.reflect_missing_executable()),
            W::Unreachable,
            W::End,
            W::LocalGet(found),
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
    if special {
        params.push(Value::Ref(class));
    }
    Ok((
        Signature {
            params,
            result: Some(Value::Ref(if special {
                OBJECT
            } else if search {
                method
            } else {
                methods
            })),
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
