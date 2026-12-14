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
    if release < 21 { &NAMES[1..] } else { NAMES }
}

pub(in crate::wasm::bytecode) fn field_type(name: &str) -> Builtin {
    if name == "NULL" {
        ConstantDesc.builtin()
    } else if name == "BSM_NULL_CONSTANT" {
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
) {
    if matches!(name, "NULL" | "BSM_NULL_CONSTANT") {
        let class = if name == "NULL" {
            NullDescriptor
        } else {
            NullBootstrap
        };
        code.push(W::StructNewDefault(
            linker.builtin_instance(class.builtin()),
        ));
        return;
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

// ACONST_NULL is a symbolic constant. Do not erase its descriptor to a Java
// null until resolveConstantDesc is called.
pub(super) fn null_value<R: Read + Seek>(
    name: &str,
    receiver: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DESCRIPTOR: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;";
    match name{
        "constantName"=>c.push(W::Call(word("_",l))),
        "constantType"|"bootstrapMethod"|"owner"=>{
            let key=match name{"constantType"=>"CD_Object","bootstrapMethod"=>"BSM_NULL_CONSTANT",_=>"CD_ConstantBootstraps"};
            let f=l.object_constant(OWNER,key);
            c.extend([W::Call(l.initialize(f.owner)),W::GlobalGet(f.index)])
        }
        "bootstrapArgs"=>c.extend([W::I32Const(0),W::ArrayNewDefault(l.classes.load("[Ljava/lang/constant/ConstantDesc;")?)]),
        "bootstrapArgsList"=>c.push(W::Call(static_call(receiver,Builtin::Collections(Collection::List),"of","()Ljava/util/List;",l)?)),
        "resolve"=>{nonnull(1,l,c);c.push(W::RefNull(NULL_REF))}
        "description"=>c.push(W::Call(word("DynamicConstantDesc[ConstantBootstraps::nullConstant()Object]",l))),
        "methodName"=>c.push(W::Call(word("nullConstant",l))),
        "refKind"=>c.push(W::I32Const(6)),
        "isOwnerInterface"=>c.push(W::I32Const(0)),
        "lookupDescriptor"=>c.push(W::Call(word(DESCRIPTOR,l))),
        "invocationType"=>c.extend([W::Call(word(DESCRIPTOR,l)),W::Call(static_call(receiver,MethodTypeDesc.builtin(),"ofDescriptor","(Ljava/lang/String;)Ljava/lang/constant/MethodTypeDesc;",l)?)]),
        "bootstrapText"=>c.push(W::Call(word("MethodHandleDesc[STATIC/ConstantBootstraps::nullConstant(MethodHandles$Lookup,String,Class)Object]",l))),
        _=>unreachable!(),
    }
    Ok(vec![])
}
