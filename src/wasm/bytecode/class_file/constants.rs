//! Platform descriptor constants use the same shared static fields as other builtins.
use super::*;

pub(in crate::wasm::bytecode) const OWNER: Builtin = Builtin::ClassFileApi(ConstantDescs);

macro_rules! descriptors {
    ($($name:literal => $text:literal),+ $(,)?) => {
        const NAMES: &[&str] = &[$($name),+];
        fn descriptor(name: &str) -> &'static str {
            match name {
                $($name => $text,)+
                _ => unreachable!("unknown ConstantDescs field"),
            }
        }
    };
}

// The shared field initializer runs in reverse order. MTD_void must see
// the CD_void instance created during the same initialization.
descriptors! {
    "MTD_void" => "()V",
    "BSM_CLASS_DATA" => "",
    "BSM_CLASS_DATA_AT" => "",
    "TRUE" => "",
    "FALSE" => "",
    "BSM_PRIMITIVE_CLASS" => "",
    "BSM_ENUM_CONSTANT" => "",
    "BSM_GET_STATIC_FINAL" => "",
    "BSM_VARHANDLE_FIELD" => "",
    "BSM_VARHANDLE_STATIC_FIELD" => "",
    "BSM_VARHANDLE_ARRAY" => "",
    "BSM_INVOKE" => "",
    "BSM_EXPLICIT_CAST" => "",
    "NULL" => "",
    "BSM_NULL_CONSTANT" => "",
    "CD_Object" => "Ljava/lang/Object;",
    "CD_String" => "Ljava/lang/String;",
    "CD_Class" => "Ljava/lang/Class;",
    "CD_Number" => "Ljava/lang/Number;",
    "CD_Integer" => "Ljava/lang/Integer;",
    "CD_Long" => "Ljava/lang/Long;",
    "CD_Float" => "Ljava/lang/Float;",
    "CD_Double" => "Ljava/lang/Double;",
    "CD_Short" => "Ljava/lang/Short;",
    "CD_Byte" => "Ljava/lang/Byte;",
    "CD_Character" => "Ljava/lang/Character;",
    "CD_Boolean" => "Ljava/lang/Boolean;",
    "CD_Void" => "Ljava/lang/Void;",
    "CD_Throwable" => "Ljava/lang/Throwable;",
    "CD_Exception" => "Ljava/lang/Exception;",
    "CD_Enum" => "Ljava/lang/Enum;",
    "CD_VarHandle" => "Ljava/lang/invoke/VarHandle;",
    "CD_MethodHandles" => "Ljava/lang/invoke/MethodHandles;",
    "CD_MethodHandles_Lookup" => "Ljava/lang/invoke/MethodHandles$Lookup;",
    "CD_MethodHandle" => "Ljava/lang/invoke/MethodHandle;",
    "CD_MethodType" => "Ljava/lang/invoke/MethodType;",
    "CD_CallSite" => "Ljava/lang/invoke/CallSite;",
    "CD_Collection" => "Ljava/util/Collection;",
    "CD_List" => "Ljava/util/List;",
    "CD_Set" => "Ljava/util/Set;",
    "CD_Map" => "Ljava/util/Map;",
    "CD_ConstantDesc" => "Ljava/lang/constant/ConstantDesc;",
    "CD_ClassDesc" => "Ljava/lang/constant/ClassDesc;",
    "CD_EnumDesc" => "Ljava/lang/Enum$EnumDesc;",
    "CD_MethodTypeDesc" => "Ljava/lang/constant/MethodTypeDesc;",
    "CD_MethodHandleDesc" => "Ljava/lang/constant/MethodHandleDesc;",
    "CD_DirectMethodHandleDesc" => "Ljava/lang/constant/DirectMethodHandleDesc;",
    "CD_VarHandleDesc" => "Ljava/lang/invoke/VarHandle$VarHandleDesc;",
    "CD_MethodHandleDesc_Kind" => "Ljava/lang/constant/DirectMethodHandleDesc$Kind;",
    "CD_DynamicConstantDesc" => "Ljava/lang/constant/DynamicConstantDesc;",
    "CD_DynamicCallSiteDesc" => "Ljava/lang/constant/DynamicCallSiteDesc;",
    "CD_ConstantBootstraps" => "Ljava/lang/invoke/ConstantBootstraps;",
    "CD_int" => "I",
    "CD_long" => "J",
    "CD_float" => "F",
    "CD_double" => "D",
    "CD_short" => "S",
    "CD_byte" => "B",
    "CD_char" => "C",
    "CD_boolean" => "Z",
    "CD_void" => "V",
}

pub(in crate::wasm::bytecode) fn names(release: u16) -> &'static [&'static str] {
    if release < 21 { &NAMES[3..] } else { NAMES }
}

pub(in crate::wasm::bytecode) fn field_type(name: &str) -> Builtin {
    if name == "NULL" {
        ConstantDesc.builtin()
    } else if matches!(name, "TRUE" | "FALSE") {
        DynamicConstantDesc.builtin()
    } else if name.starts_with("BSM_") {
        DIRECT
    } else if name == "MTD_void" {
        MethodTypeDesc.builtin()
    } else {
        ClassDesc.builtin()
    }
}

pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if name.starts_with("BSM_") {
        return bootstrap(name, linker, code);
    }
    if matches!(name, "NULL" | "TRUE" | "FALSE") {
        let (symbol, ty, method, text, flag) = if name == "NULL" {
            (
                "_",
                "CD_Object",
                "BSM_NULL_CONSTANT",
                "DynamicConstantDesc[ConstantBootstraps::nullConstant()Object]".to_string(),
                -1,
            )
        } else {
            let kind = if linker.classes.target_release() >= 25 {
                "ClassOrInterfaceDesc"
            } else {
                "ClassDesc"
            };
            (
                name,
                "CD_Boolean",
                "BSM_GET_STATIC_FINAL",
                format!(
                    "DynamicConstantDesc[ConstantBootstraps::getStaticFinal({name}/{kind}[Boolean])Boolean]"
                ),
                i32::from(name == "TRUE"),
            )
        };
        code.extend([
            W::Call(word(symbol, linker)),
            W::GlobalGet(linker.object_constant(OWNER, ty).index),
            W::GlobalGet(linker.object_constant(OWNER, method).index),
            W::Call(word(&text, linker)),
            W::I32Const(flag),
            W::StructNew(linker.builtin_instance(AnonymousDescriptor.builtin())),
        ]);
        return Ok(());
    }
    code.push(W::Call(word(descriptor(name), linker)));
    let symbol = if name == "MTD_void" {
        let void = linker.object_constant(OWNER, "CD_void");
        code.extend([
            W::RefNull(NULL_REF),
            W::GlobalGet(void.index),
            W::RefNull(NULL_REF),
        ]);
        MethodSymbol
    } else {
        ClassSymbol
    };
    code.push(W::StructNew(linker.builtin_instance(symbol.builtin())));
    Ok(())
}

// Only Java 25 canonicalizes primitive descriptors and the parsed ()V descriptor.
// Named reference descriptors remain independent objects.
pub(super) fn wrap<R: Read + Seek>(
    method: bool,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let canonical = linker.classes.target_release() >= 25;
    if canonical {
        code.extend([W::LocalSet(temp), W::Block(BlockType::Result(PAYLOAD))]);
        if !method {
            code.extend([
                W::LocalGet(temp),
                W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
                W::I32Const(1),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
        }
        for &name in NAMES {
            let text = descriptor(name);
            if (method && name != "MTD_void") || (!method && text.len() != 1) {
                continue;
            }
            let field = linker.object_constant(OWNER, name);
            code.extend([
                W::LocalGet(temp),
                W::Call(word(text, linker)),
                W::Call(linker.string_equals()),
                W::If(BlockType::Empty),
                W::Call(linker.initialize(field.owner)),
                W::GlobalGet(field.index),
                W::Br(if method { 1 } else { 2 }),
                W::End,
            ]);
        }
        if !method {
            code.push(W::End);
        }
        code.push(W::LocalGet(temp));
    }
    let symbol = if method {
        symbols::parts::empty(code);
        MethodSymbol
    } else {
        ClassSymbol
    };
    code.push(W::StructNew(linker.builtin_instance(symbol.builtin())));
    if canonical {
        code.push(W::End);
    }
    Ok(())
}

pub(super) const DIRECT: Builtin =
    Builtin::MemberEntry(super::super::memberentry::Class::DirectMethodHandleDesc);

// Build the signature and the invocation type from the same parameter list.
// The CD_* globals already exist at this point in the reverse initializer.
fn bootstrap<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (method, extra, result): (&str, &[&str], &str) = match name {
        "BSM_PRIMITIVE_CLASS" => ("primitiveClass", &[], "Class"),
        "BSM_ENUM_CONSTANT" => ("enumConstant", &[], "Enum"),
        "BSM_NULL_CONSTANT" => ("nullConstant", &[], "Object"),
        "BSM_GET_STATIC_FINAL" => ("getStaticFinal", &["Class"], "Object"),
        "BSM_VARHANDLE_FIELD" => ("fieldVarHandle", &["Class", "Class"], "VarHandle"),
        "BSM_VARHANDLE_STATIC_FIELD" => ("staticFieldVarHandle", &["Class", "Class"], "VarHandle"),
        "BSM_VARHANDLE_ARRAY" => ("arrayVarHandle", &["Class"], "VarHandle"),
        "BSM_INVOKE" => ("invoke", &["MethodHandle", "Object[]"], "Object"),
        "BSM_EXPLICIT_CAST" => ("explicitCast", &["Object"], "Object"),
        "BSM_CLASS_DATA" => ("classData", &[], "Object"),
        "BSM_CLASS_DATA_AT" => ("classDataAt", &["int"], "Object"),
        _ => unreachable!(),
    };
    let owner = if name.starts_with("BSM_CLASS_DATA") {
        "MethodHandles"
    } else {
        "ConstantBootstraps"
    };
    let params = [&["MethodHandles$Lookup", "String", "Class"][..], extra].concat();
    let key = |ty: &str| format!("CD_{}", ty.replace('$', "_"));
    let mut signature = String::from("(");
    for ty in &params {
        signature.push_str(if *ty == "Object[]" {
            "[Ljava/lang/Object;"
        } else {
            descriptor(&key(ty))
        });
    }
    signature.push(')');
    signature.push_str(descriptor(&key(result)));
    let text = format!(
        "MethodHandleDesc[STATIC/{owner}::{method}({}){result}]",
        params.join(",")
    );
    let signature = word(&signature, l);
    c.extend([
        W::Call(word(method, l)),
        W::GlobalGet(l.object_constant(OWNER, &key(owner)).index),
        W::Call(signature),
        W::Call(word(&text, l)),
        W::Call(signature),
        W::RefNull(NULL_REF),
        W::GlobalGet(l.object_constant(OWNER, &key(result)).index),
    ]);
    for ty in &params {
        if *ty == "Object[]" {
            c.extend([
                W::Call(word("[Ljava/lang/Object;", l)),
                W::StructNew(l.builtin_instance(ClassSymbol.builtin())),
            ]);
        } else {
            c.push(W::GlobalGet(l.object_constant(OWNER, &key(ty)).index));
        }
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/constant/ClassDesc;")?,
            array_size: params.len() as u32,
        },
        W::StructNew(l.builtin_instance(MethodSymbol.builtin())),
        W::StructNew(l.builtin_instance(DirectDescriptor.builtin())),
    ]);
    Ok(())
}

// DynamicConstantDesc's last field distinguishes null (-1), booleans
// (0 and 1) and disjoint ranges for explicit casts of an integer argument.
// Array-backed descriptors reuse the cached text slot for their arguments.
// Their concrete class provides toString and resolution.
pub(in crate::wasm::bytecode) const ARRAY_ARGUMENTS: i32 = -2;
const ARRAYS: Builtin = Builtin::Streams(super::super::streams::Class::Arrays);
const CHAR_BASE: i32 = 2;
const SHORT_BASE: i32 = CHAR_BASE + 65536;
const BYTE_BASE: i32 = SHORT_BASE + 65536;

pub(in crate::wasm::bytecode) fn character<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = l.classes.load_builtin(OWNER);
    use super::super::boxing::Primitive;
    c.push(W::Call(l.initialize(owner)));
    let (ty, suffix, bias) = match l.classes.builtin(class) {
        Some(Builtin::Wrapper(Primitive::Boolean)) => {
            field(class, 0, 0, c);
            c.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::GlobalGet(l.object_constant(OWNER, "TRUE").index),
                W::Else,
                W::GlobalGet(l.object_constant(OWNER, "FALSE").index),
                W::End,
                W::Call(static_call(
                    class,
                    Builtin::Http(http::Class::Optional),
                    "of",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    l,
                )?),
            ]);
            return Ok(());
        }
        Some(Builtin::Wrapper(Primitive::Byte)) => ("CD_byte", ")byte]", BYTE_BASE + 128),
        Some(Builtin::Wrapper(Primitive::Short)) => ("CD_short", ")short]", SHORT_BASE + 32768),
        _ => ("CD_char", ")char]", CHAR_BASE),
    };
    c.extend([
        W::Call(word("_", l)),
        W::GlobalGet(l.object_constant(OWNER, ty).index),
        W::GlobalGet(l.object_constant(OWNER, "BSM_EXPLICIT_CAST").index),
        W::Call(word(
            "DynamicConstantDesc[ConstantBootstraps::explicitCast(",
            l,
        )),
    ]);
    field(class, 0, 0, c);
    c.extend([
        W::Call(static_call(
            class,
            Builtin::Wrapper(super::super::boxing::Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(word(suffix, l)),
        W::Call(l.concatenate_strings(3)),
    ]);
    field(class, 0, 0, c);
    c.extend([
        W::I32Const(bias),
        W::I32Add,
        W::StructNew(l.builtin_instance(AnonymousDescriptor.builtin())),
        W::Call(static_call(
            class,
            Builtin::Http(http::Class::Optional),
            "of",
            "(Ljava/lang/Object;)Ljava/util/Optional;",
            l,
        )?),
    ]);
    Ok(())
}

fn character_argument<R: Read + Seek>(
    name: &str,
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::super::boxing::Primitive;
    for (start, bias, kind) in [
        (BYTE_BASE, BYTE_BASE + 128, Primitive::Byte),
        (SHORT_BASE, SHORT_BASE + 32768, Primitive::Short),
        (CHAR_BASE, CHAR_BASE, Primitive::Char),
    ] {
        field(receiver, 4, 0, c);
        c.extend([W::I32Const(start), W::I32GeS, W::If(BlockType::Empty)]);
        field(receiver, 4, 0, c);
        c.extend([W::I32Const(bias), W::I32Sub]);
        let ty = if name == "resolve" {
            kind
        } else {
            Primitive::Int
        };
        c.push(W::Call(l.wrapper_factory(ty)));
        match name {
            "bootstrapArgs" => c.push(W::ArrayNewFixed {
                array_type_index: l.classes.load("[Ljava/lang/constant/ConstantDesc;")?,
                array_size: 1,
            }),
            "bootstrapArgsList" => c.push(W::Call(static_call(
                receiver,
                Builtin::Collections(Collection::List),
                "of",
                "(Ljava/lang/Object;)Ljava/util/List;",
                l,
            )?)),
            _ => {}
        }
        c.extend([W::Return, W::End]);
    }
    Ok(())
}

const ENUM_FACTORY: &str =
    "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;)Ljava/lang/Enum$EnumDesc;";
const ENUM_RESOLVE: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Enum;";

pub(in crate::wasm::bytecode) fn describe_enum<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let optional = Builtin::Http(http::Class::Optional);
    // Constants with a class body have a distinct run-time class.
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Enum,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "describeConstable",
            OPTIONAL,
            l,
        )?),
        W::Call(virtual_call(optional, "get", "()Ljava/lang/Object;", l)?),
        W::LocalGet(0),
        W::Call(virtual_call(Builtin::Enum, "name", TEXT, l)?),
        W::Call(static_call(
            class,
            EnumDesc.builtin(),
            "of",
            ENUM_FACTORY,
            l,
        )?),
        W::Call(static_call(
            class,
            optional,
            "of",
            "(Ljava/lang/Object;)Ljava/util/Optional;",
            l,
        )?),
    ]);
    Ok(())
}

fn validate_name<R: Read + Seek>(
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let eq = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    let index = virtual_call(Builtin::String, "indexOf", "(I)I", l)?;
    c.push(W::Block(BlockType::Empty));
    for special in ["<init>", "<clinit>"] {
        c.extend([
            W::LocalGet(slot),
            W::Call(word(special, l)),
            W::Call(eq),
            W::BrIf(0),
        ]);
    }
    c.extend([
        W::LocalGet(slot),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
    ]);
    for b in b".;[/<>" {
        c.extend([
            W::LocalGet(slot),
            W::I32Const(i32::from(*b)),
            W::Call(index),
            W::I32Const(0),
            W::I32GeS,
            W::I32Or,
        ]);
    }
    c.push(W::If(BlockType::Empty));
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.extend([W::End, W::End]);
    Ok(())
}

fn enum_factory<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(0, l, c);
    nonnull(1, l, c);
    validate_name(1, l, c)?;
    let owner = l.classes.load_builtin(OWNER);
    c.extend([
        W::Call(l.initialize(owner)),
        W::LocalGet(1),
        W::LocalGet(0),
        W::GlobalGet(l.object_constant(OWNER, "BSM_ENUM_CONSTANT").index),
        W::Call(word("EnumDesc[", l)),
        W::LocalGet(0),
        W::Call(virtual_call(ClassDesc.builtin(), "displayName", TEXT, l)?),
        W::Call(word(".", l)),
        W::LocalGet(1),
        W::Call(word("]", l)),
        W::Call(l.concatenate_strings(5)),
        // No static bootstrap arguments.
        W::I32Const(-1),
        W::StructNew(l.builtin_instance(EnumDesc.builtin())),
    ]);
    Ok(())
}

// The represented bootstrap arguments are encoded by the final i32 field.
// Compare the class descriptor itself since displayName omits the package.
fn descriptor_equals<R: Read + Seek>(
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(receiver)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    for i in [0, 1, 2, 4] {
        field(receiver, i, 0, c);
        field(receiver, i, 1, c);
        c.push(match i {
            0 | 1 => W::Call(virtual_call(
                if i == 0 {
                    Builtin::String
                } else {
                    ClassDesc.builtin()
                },
                "equals",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            2 => W::RefEq,
            _ => W::I32Eq,
        });
        if i != 0 {
            c.push(W::I32And);
        }
    }
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    // Only read an argument array after both tags have matched.
    field(receiver, 4, 0, c);
    c.extend([
        W::I32Const(ARRAY_ARGUMENTS),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(receiver, 3, 0, c);
    field(receiver, 3, 1, c);
    c.extend([
        W::Call(static_call(
            receiver,
            ARRAYS,
            "equals",
            "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
            l,
        )?),
        W::Return,
        W::End,
    ]);
    c.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
    Ok(())
}

pub(super) fn value<R: Read + Seek>(
    name: &str,
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if name.starts_with("dynamic") {
        return dynamic(name, receiver, l, c);
    }
    let mut locals = vec![];
    if matches!(name, "description" | "resolve") {
        field(receiver, 4, 0, c);
        c.extend([
            W::I32Const(ARRAY_ARGUMENTS),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let method = if name == "description" {
            "toString"
        } else {
            "resolveConstantDesc"
        };
        locals = super::super::memberentry::emit_dynamic_constant(method, receiver, l, c)?;
        c.extend([W::Return, W::End]);
    }
    if matches!(
        name,
        "descriptorHash" | "bootstrapArgs" | "bootstrapArgsList"
    ) {
        field(receiver, 4, 0, c);
        c.extend([
            W::I32Const(ARRAY_ARGUMENTS),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        field(receiver, 3, 0, c);
        match name {
            "descriptorHash" => c.push(W::Call(static_call(
                receiver,
                ARRAYS,
                "hashCode",
                "([Ljava/lang/Object;)I",
                l,
            )?)),
            "bootstrapArgsList" => c.push(W::Call(static_call(
                receiver,
                Builtin::Collections(Collection::List),
                "of",
                "([Ljava/lang/Object;)Ljava/util/List;",
                l,
            )?)),
            _ => {
                let array = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
                c.push(W::LocalSet(1));
                super::super::crypto::clone_array(array, 1, 2, 3, false, c);
                c.push(W::LocalGet(2));
                locals = vec![PAYLOAD, PAYLOAD, ValType::I32];
            }
        }
        c.extend([W::Return, W::End]);
    }
    match name {
        "enumOf" => enum_factory(l, c)?,
        "enumResolve" => {
            field(receiver, 1, 0, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    ConstantDesc.builtin(),
                    "resolveConstantDesc",
                    "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;",
                    l,
                )?),
            ]);
            field(receiver, 0, 0, c);
            c.push(W::Call(static_call(
                receiver,
                Builtin::Enum,
                "valueOf",
                "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;",
                l,
            )?));
        }
        "enumBridge" => c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                EnumDesc.builtin(),
                "resolveConstantDesc",
                ENUM_RESOLVE,
                l,
            )?),
        ]),
        "descriptorEquals" => descriptor_equals(receiver, l, c)?,
        "descriptorHash" => {
            field(receiver, 3, 0, c);
            c.push(W::Call(virtual_call(
                Builtin::String,
                "hashCode",
                "()I",
                l,
            )?));
        }
        "constantName" | "methodName" => field(receiver, 0, 0, c),
        "constantType" | "owner" => field(receiver, 1, 0, c),
        "bootstrapMethod" | "lookupDescriptor" => field(receiver, 2, 0, c),
        "description" | "bootstrapText" => field(receiver, 3, 0, c),
        "invocationType" => field(receiver, 4, 0, c),
        "resolveHandle" => resolve_handle(receiver, l, c)?,
        "refKind" => c.push(W::I32Const(6)),
        "isOwnerInterface" => c.push(W::I32Const(0)),
        "bootstrapArgs" | "bootstrapArgsList" | "resolve" => {
            if name == "resolve" {
                c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                const DETAIL: &str = r#"Cannot invoke "java.lang.invoke.MethodHandles$Lookup.findClass(String)" because "lookup" is null"#;
                c.extend(exceptions::new_throwable(
                    l.exception(Builtin::NullPointerException),
                    W::RefNull(NULL_REF),
                    W::Call(word(DETAIL, l)),
                    false,
                ));
                c.push(W::LocalSet(1));
                c.extend(exceptions::new_throwable(
                    l.exception(Builtin::BootstrapMethodError),
                    W::LocalGet(1),
                    W::Call(word(
                        &format!("java.lang.NullPointerException: {DETAIL}"),
                        l,
                    )),
                    true,
                ));
                c.extend([W::Throw(exceptions::TAG), W::End]);
            }
            character_argument(name, receiver, l, c)?;
            // -1 denotes NULL. Boolean descriptors carry their declaring class
            // as the only static argument to getStaticFinal.
            field(receiver, 4, 0, c);
            c.extend([W::I32Const(-1), W::I32Eq, W::If(BlockType::Result(PAYLOAD))]);
            match name {
                "resolve" => {
                    c.extend([W::RefNull(NULL_REF), W::Else]);
                    field(receiver, 4, 0, c);
                    c.push(W::Call(static_call(
                        receiver,
                        Builtin::by_name("java/lang/Boolean").unwrap(),
                        "valueOf",
                        "(Z)Ljava/lang/Boolean;",
                        l,
                    )?));
                }
                "bootstrapArgs" => {
                    let array = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
                    c.extend([W::I32Const(0), W::ArrayNewDefault(array), W::Else]);
                    field(receiver, 1, 0, c);
                    c.push(W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    });
                }
                _ => {
                    let list = Builtin::Collections(Collection::List);
                    c.extend([
                        W::Call(static_call(receiver, list, "of", "()Ljava/util/List;", l)?),
                        W::Else,
                    ]);
                    field(receiver, 1, 0, c);
                    c.push(W::Call(static_call(
                        receiver,
                        list,
                        "of",
                        "(Ljava/lang/Object;)Ljava/util/List;",
                        l,
                    )?));
                }
            }
            c.push(W::End);
        }
        _ => unreachable!(),
    }
    Ok(locals)
}

// Only the two platform owners are possible. Retain that information through
// Lookup.findStatic, which still performs access and signature checks.
fn resolve_handle<R: Read + Seek>(
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::super::reflection::Hint;
    let lookup = language::lookup::BUILTIN;
    let owners = [
        language::Class::ConstantBootstraps,
        language::Class::MethodHandles,
    ]
    .map(|owner| Hint::ClassLiteral(l.classes.load_builtin(Builtin::Language(owner))));
    let hint = l.merge_hint(owners[0], owners[1]);
    let target = crate::java::classfile::MethodRef {
        class: lookup.name().into(),
        name: "findStatic".into(),
        descriptor: language::method_handle::member::FIND.into(),
    };
    let (find, _) =
        l.virtual_call_with_hints(receiver, &target, false, None, [hint, None, None])?;
    // These fields are always the concrete symbols built above. Their
    // erased entry points are also available before Java 21.
    c.push(W::LocalGet(1));
    for (slot, symbol) in [(1, ClassSymbol), (4, MethodSymbol)] {
        if slot == 4 {
            field(receiver, 0, 0, c);
        }
        field(receiver, slot, 0, c);
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                symbol.builtin(),
                "resolveConstantDesc",
                "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;",
                l,
            )?),
        ]);
    }
    c.push(W::Call(find));
    Ok(())
}

pub(super) const BOOTSTRAP_FACTORY: &str = "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/DirectMethodHandleDesc;";

// Build one complete parameter vector and delegate to the same validators as
// explicit MethodTypeDesc.of and MethodHandleDesc.ofMethod calls.
pub(super) fn factory<R: Read + Seek>(
    receiver: u32,
    call_site: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::memberentry;
    let third = if call_site {
        "CD_MethodType"
    } else {
        "CD_Class"
    };
    let array = l.classes.load("[Ljava/lang/constant/ClassDesc;")?;
    nonnull(3, l, c);
    c.extend([
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::LocalTee(4),
        W::I32Const(3),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(5),
    ]);
    for (index, name) in ["CD_MethodHandles_Lookup", "CD_String", third]
        .iter()
        .enumerate()
    {
        c.extend([
            W::LocalGet(5),
            cast(array),
            W::I32Const(index as i32),
            W::GlobalGet(l.object_constant(OWNER, name).index),
            W::ArraySet(array),
        ]);
    }
    let kind = l.object_constant(handles::KIND, "STATIC");
    c.extend([
        W::LocalGet(5),
        cast(array),
        W::I32Const(3),
        W::LocalGet(3),
        cast(array),
        W::I32Const(0),
        W::LocalGet(4),
        W::ArrayCopy { array_type_index_dst: array, array_type_index_src: array },
        W::Call(l.initialize(kind.owner)),
        W::GlobalGet(kind.index),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(5),
        W::Call(static_call(receiver, MethodTypeDesc.builtin(), "of",
            "(Ljava/lang/constant/ClassDesc;[Ljava/lang/constant/ClassDesc;)Ljava/lang/constant/MethodTypeDesc;", l)?),
        W::Call(static_call(receiver, Builtin::MemberEntry(memberentry::Class::MethodHandleDesc),
            "ofMethod", memberentry::METHOD_FACTORY, l)?),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

// Share the array-backed representation with constant-pool entries. The
// constructor also initializes subclasses allocated by guest bytecode.
fn dynamic<R: Read + Seek>(
    name: &str,
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    let array = l.classes.load("[Ljava/lang/constant/ConstantDesc;")?;
    let init = name == "dynamicInit";
    let offset = u32::from(init);
    nonnull(offset, l, c);
    if matches!(name, "dynamicEmpty" | "dynamicOf") {
        c.extend([
            LocalGet(0),
            Call(word("_", l)),
            LocalGet(0),
            Call(virtual_call(
                Builtin::MemberEntry(super::super::memberentry::Class::DirectMethodHandleDesc),
                "invocationType",
                "()Ljava/lang/constant/MethodTypeDesc;",
                l,
            )?),
            Call(virtual_call(
                MethodTypeDesc.builtin(),
                "returnType",
                "()Ljava/lang/constant/ClassDesc;",
                l,
            )?),
        ]);
        if name == "dynamicEmpty" {
            c.extend([I32Const(0), ArrayNewDefault(array)]);
        } else {
            c.push(LocalGet(1));
        }
        c.push(Call(static_call(receiver,DynamicConstantDesc.builtin(),"ofNamed","(Ljava/lang/constant/DirectMethodHandleDesc;Ljava/lang/String;Ljava/lang/constant/ClassDesc;[Ljava/lang/constant/ConstantDesc;)Ljava/lang/constant/DynamicConstantDesc;",l)?));
        return Ok(vec![]);
    }
    nonnull(offset + 1, l, c);
    validate_name(offset + 1, l, c)?;
    nonnull(offset + 2, l, c);
    nonnull(offset + 3, l, c);
    if name == "dynamicCanonical" {
        let owner = l.classes.load_builtin(OWNER);
        c.extend([
            Call(l.initialize(owner)),
            LocalGet(3),
            cast(array),
            ArrayLen,
            I32Eqz,
            If(BlockType::Empty),
        ]);
        // Canonicalization keys are nominal handles. A descriptor reconstructed
        // from a class file need not be the singleton held by ConstantDescs.
        let equals = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?;
        for key in [
            "BSM_NULL_CONSTANT",
            "BSM_ENUM_CONSTANT",
            "BSM_PRIMITIVE_CLASS",
        ] {
            c.extend([
                LocalGet(0),
                GlobalGet(l.object_constant(OWNER, key).index),
                Call(equals),
                If(BlockType::Empty),
            ]);
            match key {
                "BSM_NULL_CONSTANT" => c.extend([
                    GlobalGet(l.object_constant(OWNER, "NULL").index),
                    Return,
                ]),
                "BSM_ENUM_CONSTANT" => c.extend([
                    LocalGet(2),
                    LocalGet(1),
                    Call(static_call(
                        receiver,
                        EnumDesc.builtin(),
                        "of",
                        "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;)Ljava/lang/Enum$EnumDesc;",
                        l,
                    )?),
                    Return,
                ]),
                _ => {
                    // A valid constant name need not be a valid type descriptor.
                    // OpenJDK falls back to the original symbol if parsing fails.
                    c.extend([
                        LocalGet(2),
                        GlobalGet(l.object_constant(OWNER, "CD_Class").index),
                        Call(equals),
                        If(BlockType::Empty),
                        Block(BlockType::Result(PAYLOAD)),
                        TryTable(
                            BlockType::Empty,
                            std::borrow::Cow::Borrowed(&[wasm_encoder::Catch::One {
                                tag: exceptions::TAG,
                                label: 0,
                            }]),
                        ),
                        LocalGet(1),
                        Call(static_call(
                            receiver,
                            ClassDesc.builtin(),
                            "ofDescriptor",
                            "(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",
                            l,
                        )?),
                        Return,
                        End,
                        Unreachable,
                        End,
                        Drop,
                        End,
                    ]);
                }
            }
            c.push(End);
        }
        c.push(End);
    }
    super::super::crypto::clone_array(array, offset + 3, offset + 4, offset + 5, false, c);
    if init {
        for (field_index, slot) in [2, 3, 1, 5].into_iter().enumerate() {
            c.extend([
                LocalGet(0),
                cast(receiver),
                LocalGet(slot),
                StructSet {
                    struct_type_index: receiver,
                    field_index: field_index as u32,
                },
            ]);
        }
        c.extend([
            LocalGet(0),
            cast(receiver),
            I32Const(ARRAY_ARGUMENTS),
            StructSet {
                struct_type_index: receiver,
                field_index: 4,
            },
        ]);
    } else {
        c.extend([
            LocalGet(1),
            LocalGet(2),
            LocalGet(0),
            LocalGet(4),
            I32Const(ARRAY_ARGUMENTS),
            StructNew(l.builtin_instance(AnonymousDescriptor.builtin())),
        ]);
    }
    Ok(vec![PAYLOAD, ValType::I32])
}
