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
    if name == "MTD_void" {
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
