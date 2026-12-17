//! Guest offsets are byte positions in a logical array, never process addresses.
use super::*;
use crate::wasm::bytecode::{
    arrays::{self, Component},
    documents::virtual_call,
    exceptions::TAG,
};

macro_rules! operations {
    ($($kind:literal => $desc:literal),*) => {
        pub(super) const API: &[Entry] = &[
            ("objectFieldOffset","(Ljava/lang/reflect/Field;)J",PUBLIC),
            ("staticFieldOffset","(Ljava/lang/reflect/Field;)J",PUBLIC),
            ("staticFieldBase","(Ljava/lang/reflect/Field;)Ljava/lang/Object;",PUBLIC),
            ("park","(ZJ)V",PUBLIC),
            ("unpark","(Ljava/lang/Object;)V",PUBLIC),
            ("invokeCleaner","(Ljava/nio/ByteBuffer;)V",PUBLIC),
            ("getLoadAverage","([DI)I",PUBLIC),
            ("allocateMemory","(J)J",PUBLIC),
            ("freeMemory","(J)V",PUBLIC),
            ("reallocateMemory","(JJ)J",PUBLIC),
            ("copyMemory","(JJJ)V",PUBLIC),
            ("copyMemory","(Ljava/lang/Object;JLjava/lang/Object;JJ)V",PUBLIC),
            ("setMemory","(JJB)V",PUBLIC),
            ("setMemory","(Ljava/lang/Object;JJB)V",PUBLIC),
            ("getAddress","(J)J",PUBLIC),
            ("putAddress","(JJ)V",PUBLIC),
            ("getByte","(J)B",PUBLIC),
            ("putByte","(JB)V",PUBLIC),
            ("getChar","(J)C",PUBLIC),
            ("putChar","(JC)V",PUBLIC),
            ("getShort","(J)S",PUBLIC),
            ("putShort","(JS)V",PUBLIC),
            ("getInt","(J)I",PUBLIC),
            ("putInt","(JI)V",PUBLIC),
            ("getLong","(J)J",PUBLIC),
            ("putLong","(JJ)V",PUBLIC),
            ("getFloat","(J)F",PUBLIC),
            ("putFloat","(JF)V",PUBLIC),
            ("getDouble","(J)D",PUBLIC),
            ("putDouble","(JD)V",PUBLIC),
            ("getUnsafe", "()Lsun/misc/Unsafe;", PUBLIC | STATIC),
            ("ensureClassInitialized","(Ljava/lang/Class;)V",PUBLIC),
            ("shouldBeInitialized","(Ljava/lang/Class;)Z",PUBLIC),
            ("allocateInstance","(Ljava/lang/Class;)Ljava/lang/Object;",PUBLIC),
            ("addressSize", "()I", PUBLIC),
            ("pageSize", "()I", PUBLIC),
            ("arrayBaseOffset","(Ljava/lang/Class;)I",PUBLIC),
            ("arrayIndexScale","(Ljava/lang/Class;)I",PUBLIC),
            ("throwException","(Ljava/lang/Throwable;)V",PUBLIC),
            ("loadFence","()V",PUBLIC), ("storeFence","()V",PUBLIC), ("fullFence","()V",PUBLIC),
            $(
                (concat!("get",$kind),concat!("(Ljava/lang/Object;J)",$desc),PUBLIC),
                (concat!("put",$kind),concat!("(Ljava/lang/Object;J",$desc,")V"),PUBLIC),
                (concat!("get",$kind,"Volatile"),concat!("(Ljava/lang/Object;J)",$desc),PUBLIC),
                (concat!("put",$kind,"Volatile"),concat!("(Ljava/lang/Object;J",$desc,")V"),PUBLIC),
            )*
            ("compareAndSwapObject","(Ljava/lang/Object;JLjava/lang/Object;Ljava/lang/Object;)Z",PUBLIC|FINAL),
            ("compareAndSwapInt","(Ljava/lang/Object;JII)Z",PUBLIC|FINAL),
            ("compareAndSwapLong","(Ljava/lang/Object;JJJ)Z",PUBLIC|FINAL),
            ("putOrderedObject","(Ljava/lang/Object;JLjava/lang/Object;)V",PUBLIC),
            ("putOrderedInt","(Ljava/lang/Object;JI)V",PUBLIC),
            ("putOrderedLong","(Ljava/lang/Object;JJ)V",PUBLIC),
            ("getAndAddInt","(Ljava/lang/Object;JI)I",PUBLIC|FINAL),
            ("getAndAddLong","(Ljava/lang/Object;JJ)J",PUBLIC|FINAL),
            ("getAndSetObject","(Ljava/lang/Object;JLjava/lang/Object;)Ljava/lang/Object;",PUBLIC|FINAL),
            ("getAndSetInt","(Ljava/lang/Object;JI)I",PUBLIC|FINAL),
            ("getAndSetLong","(Ljava/lang/Object;JJ)J",PUBLIC|FINAL),
        ];
    }
}
operations!("Boolean"=>"Z","Byte"=>"B","Short"=>"S","Char"=>"C","Int"=>"I","Long"=>"J","Float"=>"F","Double"=>"D","Object"=>"Ljava/lang/Object;");

pub(super) fn emit<R: Read + Seek>(
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    match name {
        "park" | "unpark" | "invokeCleaner" | "getLoadAverage" => {
            return super::runtime::emit(name, l, c);
        }
        "objectFieldOffset" | "staticFieldOffset" | "staticFieldBase" => {
            return super::fields::offset(name, l, c);
        }
        "allocateMemory" | "freeMemory" | "reallocateMemory" => {
            return super::native::allocation(name, l, c);
        }
        "setMemory" | "copyMemory" => return super::bulk::emit(name, desc, l, c),
        _ if desc.starts_with("(J") => {
            let write = name.starts_with("put");
            let kind = desc.as_bytes()[if write { 2 } else { 3 }];
            let locals = super::scalar::emit(kind, write, 1, if write { 3 } else { 2 }, l, &mut c)?;
            c.push(W::End);
            return Ok(Body::new(locals, c));
        }
        "getUnsafe" => throw(Builtin::SecurityException, l, &mut c),
        "ensureClassInitialized" | "shouldBeInitialized" => {
            nonnull(1, l, &mut c);
            let function = if name == "ensureClassInitialized" {
                l.initialize_mirror()
            } else {
                l.should_initialize_mirror()
            };
            c.extend([W::LocalGet(1), W::Call(function)]);
        }
        "allocateInstance" => return super::allocate::emit(l, c),
        "addressSize" => c.push(W::I32Const(8)),
        "pageSize" => c.push(W::I32Const(4096)),
        "throwException" => {
            nonnull(1, l, &mut c);
            c.extend([W::LocalGet(1), W::Throw(TAG)]);
        }
        // Cooperative guest threads switch only at explicit scheduler calls.
        // These operations have no suspension points or shared host memory.
        "loadFence" | "storeFence" | "fullFence" => {}
        "arrayBaseOffset" | "arrayIndexScale" => {
            nonnull(1, l, &mut c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::IllegalArgumentException, l, &mut c);
            c.push(W::End);
            if name == "arrayBaseOffset" {
                c.push(W::I32Const(16));
            } else {
                for d in ["[B", "[Z", "[S", "[C", "[J", "[D"] {
                    let heap = l.classes.load(d)?;
                    c.extend([
                        W::LocalGet(1),
                        W::Call(l.class_mirror(heap).1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::I32Const(arrays::element_width(d.as_bytes()[1])),
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(W::I32Const(4));
            }
        }
        _ => return element(name, desc, l, c),
    }
    c.push(W::End);
    Ok(Body::new([], c))
}

fn element<R: Read + Seek>(
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    let suffix = desc.strip_prefix("(Ljava/lang/Object;J").unwrap();
    let kind = suffix.trim_start_matches(')').as_bytes()[0];
    let reference = kind == b'L';
    let component = if reference {
        Component::Reference(crate::wasm::bytecode::classes::OBJECT)
    } else {
        Component::Primitive(kind)
    };
    let heap = if reference {
        l.classes.load("[Ljava/lang/Object;")?;
        l.classes.reference_array().unwrap()
    } else {
        l.classes.load(&format!("[{}", kind as char))?
    };
    let cas = name.starts_with("compareAndSwap");
    let put = name.starts_with("put");
    let add = name.starts_with("getAndAdd");
    let update = add || name.starts_with("getAndSet");
    let index = if cas {
        5
    } else if put || update {
        4
    } else {
        3
    };
    let member = index + 1;
    let old = index + 2;
    let size = arrays::element_width(kind);
    let ty = component.kind().wasm();
    let mut locals = vec![ValType::I32, PAYLOAD];
    if update {
        locals.push(ty);
    }
    if !reference {
        // Keep aligned, same-type arrays on the direct WasmGC path.
        // Other primitive views share the byte-addressable storage path.
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::LocalGet(1),
            W::RefTestNonNull(arrays::ARRAY_HEAP),
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(heap)),
            W::I32Eqz,
            W::LocalGet(2),
            W::I64Const(i64::from(size - 1)),
            W::I64And,
            W::I64Eqz,
            W::I32Eqz,
            W::I32Or,
            W::I32And,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        if cas || update {
            // Int and long updates use the same checked getter and setter
            // as plain access. No guest scheduling point separates them.
            let owner = Builtin::Unsupported(Unsafe);
            let (get, set, read, write) = if kind == b'J' {
                (
                    "getLong",
                    "putLong",
                    "(Ljava/lang/Object;J)J",
                    "(Ljava/lang/Object;JJ)V",
                )
            } else {
                (
                    "getInt",
                    "putInt",
                    "(Ljava/lang/Object;J)I",
                    "(Ljava/lang/Object;JI)V",
                )
            };
            let args = || [W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)];
            c.extend(args());
            c.push(W::Call(virtual_call(owner, get, read, l)?));
            if cas {
                c.extend([
                    W::LocalGet(3),
                    if kind == b'J' { W::I64Ne } else { W::I32Ne },
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            } else {
                c.push(W::LocalSet(old));
            }
            c.extend(args());
            if add {
                c.push(W::LocalGet(old));
            }
            c.push(W::LocalGet(if cas { 4 } else { 3 }));
            if add {
                c.push(if kind == b'J' { W::I64Add } else { W::I32Add });
            }
            c.extend([
                W::Call(virtual_call(owner, set, write, l)?),
                if cas {
                    W::I32Const(1)
                } else {
                    W::LocalGet(old)
                },
                W::Return,
            ]);
        } else {
            locals.extend(super::scalar::emit(kind, put, 2, index + 2, l, &mut c)?);
        }
        c.push(W::End);
    }
    nonnull(1, l, &mut c);
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(arrays::ARRAY_HEAP),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    super::fields::resolve(member, l, &mut c)?;
    c.push(W::Else);
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(heap)),
        W::I32Eqz,
        W::LocalGet(2),
        W::I64Const(i64::from(size - 1)),
        W::I64And,
        W::I64Eqz,
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, &mut c);
    c.push(W::End);
    // Check the full offset before narrowing to a Wasm array index.
    let offset = || {
        [
            W::LocalGet(2),
            W::I64Const(16),
            W::I64Sub,
            W::I64Const(i64::from(size.trailing_zeros())),
            W::I64ShrU,
        ]
    };
    c.extend(offset());
    c.extend([
        W::LocalGet(1),
        cast(heap),
        W::ArrayLen,
        W::I64ExtendI32U,
        W::I64GeU,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::ArrayIndexOutOfBoundsException, l, &mut c);
    c.push(W::End);
    c.extend(offset());
    c.extend([W::I32WrapI64, W::LocalSet(index)]);
    c.push(W::End);
    let address = || [W::LocalGet(1), cast(heap), W::LocalGet(index)];
    if !put {
        c.extend([
            W::LocalGet(member),
            W::RefIsNull,
            W::If(BlockType::Result(ty)),
        ]);
        c.extend(address());
        c.push(component.get(heap));
        c.extend([
            W::Else,
            W::LocalGet(member),
            W::LocalGet(1),
            W::Call(super::fields::accessor(kind, false, l)?),
            W::End,
        ]);
        if update {
            c.push(W::LocalSet(old));
        }
    }
    if cas {
        c.extend([
            W::LocalGet(3),
            match kind {
                b'L' => W::RefEq,
                b'J' => W::I64Eq,
                _ => W::I32Eq,
            },
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    if put || cas || update {
        let value = if cas { 4 } else { 3 };
        c.extend([W::LocalGet(member), W::RefIsNull, W::If(BlockType::Empty)]);
        if reference {
            c.extend([
                W::LocalGet(1),
                W::LocalGet(value),
                W::Call(l.array_helper(arrays::Helper::StoreFits)),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::ArrayStoreException, l, &mut c);
            c.push(W::End);
        }
        c.extend(address());
        let append_value = |code: &mut Vec<W<'static>>| {
            if add {
                code.push(W::LocalGet(old));
            }
            code.push(W::LocalGet(value));
            if add {
                code.push(if kind == b'J' { W::I64Add } else { W::I32Add });
            }
        };
        append_value(&mut c);
        c.extend([
            W::ArraySet(heap),
            W::Else,
            W::LocalGet(member),
            W::LocalGet(1),
        ]);
        append_value(&mut c);
        c.extend([W::Call(super::fields::accessor(kind, true, l)?), W::End]);
        if update {
            c.push(W::LocalGet(old));
        }
        if cas {
            c.push(W::I32Const(1));
        }
    }
    c.push(W::End);

    Ok(Body::new(locals, c))
}
