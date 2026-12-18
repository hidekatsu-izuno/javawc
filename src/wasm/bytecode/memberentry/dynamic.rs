use super::*;
use crate::wasm::bytecode::{documents::cast, streams};
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
    match m.name {
        "resolveCallSiteDesc" => return resolve(class, a, l, c),
        "toString" => return text(class, a, l, c),
        "equals" => {
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
                W::Block(BlockType::Empty),
                W::LocalGet(1),
                W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                W::I32Eqz,
                W::BrIf(0),
            ]);
            let eq = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?;
            for slot in [0, 3, 1, 2] {
                field(class, slot, 0, c);
                field(class, slot, 1, c);
                let method = if slot == 3 {
                    static_call(
                        class,
                        ARRAYS,
                        "equals",
                        "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
                        l,
                    )?
                } else {
                    eq
                };
                c.extend([W::Call(method), W::I32Eqz, W::BrIf(0)]);
            }
            c.extend([W::I32Const(1), W::Return, W::End, W::I32Const(0)]);
        }
        "hashCode" => {
            let hash = virtual_call(Builtin::Object, "hashCode", "()I", l)?;
            c.push(W::I32Const(1));
            for slot in 0..4 {
                c.extend([W::I32Const(31), W::I32Mul]);
                field(class, slot, 0, c);
                let method = if slot == 3 {
                    static_call(class, ARRAYS, "hashCode", "([Ljava/lang/Object;)I", l)?
                } else {
                    hash
                };
                c.extend([W::Call(method), W::I32Add]);
            }
        }
        "invocationName" => field(class, 1, 0, c),
        "invocationType" => field(class, 2, 0, c),
        "bootstrapMethod" => field(class, 0, 0, c),
        "bootstrapArgs" => {
            field(class, 3, 0, c);
            c.push(W::LocalSet(1));
            crypto::clone_array(a, 1, 2, 3, false, c);
            c.push(W::LocalGet(2));
            return Ok(vec![PAYLOAD, PAYLOAD, INT]);
        }
        "of" | "withArgs" | "withNameAndType" => {
            let ctor = m.name == "of";
            let args = m.desc.contains("[L");
            let named = m.desc.contains("Ljava/lang/String;");
            let param = if ctor {
                if args {
                    4
                } else if named {
                    3
                } else {
                    2
                }
            } else if args {
                2
            } else {
                3
            };
            if named {
                handles::check_name(1, l, c)?;
                nonnull(2, l, c);
            } else if ctor {
                nonnull(1, l, c);
            }
            if ctor {
                nonnull(0, l, c);
            }
            if args {
                nonnull(param - 1, l, c);
                crypto::clone_array(a, param - 1, param, param + 1, false, c);
                // Validate the private snapshot, consuming the saved length.
                c.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(param + 1),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(param),
                    cast(a),
                    W::LocalGet(param + 1),
                    W::I32Const(1),
                    W::I32Sub,
                    W::LocalTee(param + 1),
                    W::ArrayGet(a),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NullPointerException, l, c);
                c.extend([W::End, W::Br(0), W::End, W::End]);
            }
            if ctor {
                c.push(W::LocalGet(0))
            } else {
                field(class, 0, 0, c)
            }
            if named {
                c.extend([W::LocalGet(1), W::LocalGet(2)])
            } else if ctor {
                c.extend([W::Call(concat::word("_", l)), W::LocalGet(1)])
            } else {
                field(class, 1, 0, c);
                field(class, 2, 0, c)
            }
            if args {
                c.push(W::LocalGet(param))
            } else if ctor {
                c.extend([W::I32Const(0), W::ArrayNewDefault(a)])
            } else {
                field(class, 3, 0, c)
            }
            // Register the result as a receiver even when only the static factory is reachable.
            c.push(W::StructNew(DynamicCallSiteDesc.ty(l)));
            return Ok(vec![PAYLOAD, INT]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// The extra arguments are symbolic constants. Only the bootstrap handle and
// invocation type are resolved with the caller's lookup. In particular, a
// ClassDesc passed as an extra argument must not turn into a Class.
fn resolve<R: Read + Seek>(
    class: u32,
    args: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::language::{call_site, method_handle};
    use W::*;
    const HANDLE: u32 = 2;
    const EXTRA: u32 = 3;
    const ARRAY: u32 = 4;
    const LEN: u32 = 5;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    field(class, 0, 0, c);
    c.extend([
        LocalGet(1),
        call(
            Builtin::MemberEntry(MethodHandleDesc),
            "resolveConstantDesc",
            "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/invoke/MethodHandle;",
            l,
        )?,
        LocalSet(HANDLE),
    ]);
    field(class, 3, 0, c);
    c.extend([
        LocalTee(EXTRA),
        cast(args),
        ArrayLen,
        LocalTee(LEN),
        I32Const(3),
        I32Add,
        ArrayNewDefault(array),
        LocalSet(ARRAY),
    ]);
    for slot in 0..3 {
        c.extend([LocalGet(ARRAY), cast(array), I32Const(slot)]);
        if slot == 0 {
            c.push(LocalGet(1));
        } else {
            field(class, slot as u32, 0, c);
            if slot == 2 {
                // The erased entry point is available on every supported release.
                c.extend([
                    LocalGet(1),
                    call(
                        Builtin::ClassFileApi(class_file::Class::MethodSymbol),
                        "resolveConstantDesc",
                        "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;",
                        l,
                    )?,
                ]);
            }
        }
        c.push(ArraySet(array));
    }
    c.extend([
        LocalGet(ARRAY),
        cast(array),
        I32Const(3),
        LocalGet(EXTRA),
        cast(args),
        I32Const(0),
        LocalGet(LEN),
        ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: args,
        },
        LocalGet(HANDLE),
        LocalGet(ARRAY),
        call(
            method_handle::HANDLE,
            "invokeWithArguments",
            "([Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?,
    ]);
    let site = l.classes.load_builtin(call_site::BASE);
    l.checked_cast(site, EXTRA, c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, INT])
}

fn text<R: Read + Seek>(
    class: u32,
    args: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::builder::TextBuilder;
    use W::*;
    let direct = Builtin::MemberEntry(DirectMethodHandleDesc);
    let b = TextBuilder::start(1, l, c)?;
    b.append([Call(concat::word("DynamicCallSiteDesc[", l))], c);
    let mut owner = vec![];
    field(class, 0, 0, &mut owner);
    owner.extend([
        call(direct, "owner", "()Ljava/lang/constant/ClassDesc;", l)?,
        call(CLASS, "displayName", TEXT, l)?,
    ]);
    b.append(owner, c);
    b.append([Call(concat::word("::", l))], c);
    let mut method = vec![];
    field(class, 0, 0, &mut method);
    method.push(call(direct, "methodName", TEXT, l)?);
    b.append(method, c);
    b.append([Call(concat::word("(", l))], c);
    field(class, 1, 0, c);
    c.extend([
        LocalTee(2),
        Call(concat::word("_", l)),
        Call(l.string_equals()),
        I32Eqz,
        If(BlockType::Empty),
    ]);
    b.append([LocalGet(2)], c);
    b.append([Call(concat::word("/", l))], c);
    c.push(End);
    field(class, 3, 0, c);
    c.extend([
        LocalSet(2),
        Block(BlockType::Empty),
        Loop(BlockType::Empty),
        LocalGet(3),
        LocalGet(2),
        cast(args),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(3),
        If(BlockType::Empty),
    ]);
    b.append([Call(concat::word(",", l))], c);
    c.push(End);
    b.append(
        [
            LocalGet(2),
            cast(args),
            LocalGet(3),
            ArrayGet(args),
            call(Builtin::Object, "toString", TEXT, l)?,
        ],
        c,
    );
    c.extend([
        LocalGet(3),
        I32Const(1),
        I32Add,
        LocalSet(3),
        Br(0),
        End,
        End,
    ]);
    b.append([Call(concat::word("):", l))], c);
    let mut ty = vec![];
    field(class, 2, 0, &mut ty);
    ty.push(call(METHOD, "displayDescriptor", TEXT, l)?);
    b.append(ty, c);
    b.append([Call(concat::word("]", l))], c);
    b.finish(c);
    Ok(vec![PAYLOAD, PAYLOAD, INT])
}
