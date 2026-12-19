//! JSP translation metadata. TagInfo holds the original descriptor arrays
//! and delegates validation to the application's TagExtraInfo instance.
use super::{
    Class,
    Class::*,
    GET_STRING, Op,
    emit::{cast, set, virtual_method},
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        exceptions::PAYLOAD,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const BASIC: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/jsp/tagext/TagLibraryInfo;Ljakarta/servlet/jsp/tagext/TagExtraInfo;[Ljakarta/servlet/jsp/tagext/TagAttributeInfo;)V";
const DISPLAY: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/jsp/tagext/TagLibraryInfo;Ljakarta/servlet/jsp/tagext/TagExtraInfo;[Ljakarta/servlet/jsp/tagext/TagAttributeInfo;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljakarta/servlet/jsp/tagext/TagVariableInfo;)V";
const DYNAMIC: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/jsp/tagext/TagLibraryInfo;Ljakarta/servlet/jsp/tagext/TagExtraInfo;[Ljakarta/servlet/jsp/tagext/TagAttributeInfo;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljakarta/servlet/jsp/tagext/TagVariableInfo;Z)V";
const EXTRA: &str = "()Ljakarta/servlet/jsp/tagext/TagExtraInfo;";

runtime_methods! {
    [pub(super) fn] class, name, descriptor => Op;
    (JspIdConsumer, "setJspId", "(Ljava/lang/String;)V") => Op::Abstract,
    (PageData | TagLibraryValidator, "<init>", "()V") => Op::Noop,
    (PageData, "getInputStream", "()Ljava/io/InputStream;") => Op::Abstract,
    (TagLibraryValidator, "setInitParameters", "(Ljava/util/Map;)V") => Op::StoreFields {start:0,count:1},
    (TagLibraryValidator, "getInitParameters", "()Ljava/util/Map;") => Op::Field(0),
    (TagLibraryValidator, "validate", "(Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/jsp/tagext/PageData;)[Ljakarta/servlet/jsp/tagext/ValidationMessage;") => Op::Null,
    (TagLibraryValidator, "release", "()V") => Op::Noop,
    (ValidationMessage, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Op::StoreFields {start:0,count:2},
    (ValidationMessage, "getId", GET_STRING) => Op::Field(0),
    (ValidationMessage, "getMessage", GET_STRING) => Op::Field(1),
    (FunctionInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V") => Op::StoreFields {start:0,count:3},
    (FunctionInfo | TagFileInfo, "getName", GET_STRING) => Op::Field(0),
    (FunctionInfo, "getFunctionClass", GET_STRING) => Op::Field(1),
    (FunctionInfo, "getFunctionSignature", GET_STRING) => Op::Field(2),
    (TagFileInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljakarta/servlet/jsp/tagext/TagInfo;)V") => Op::StoreFields {start:0,count:3},
    (TagFileInfo, "getPath", GET_STRING) => Op::Field(1),
    (TagFileInfo, "getTagInfo", "()Ljakarta/servlet/jsp/tagext/TagInfo;") => Op::Field(2),
    (VariableInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;ZI)V") => Op::StoreFields {start:0,count:4},
    (VariableInfo, "getVarName", GET_STRING) => Op::Field(0),
    (VariableInfo, "getClassName", GET_STRING) => Op::Field(1),
    (VariableInfo, "getDeclare", "()Z") => Op::Field(2),
    (VariableInfo, "getScope", "()I") => Op::Field(3),
    (TagVariableInfo, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ZI)V") => Op::StoreFields {start:0,count:5},
    (TagVariableInfo, "getNameGiven", GET_STRING) => Op::Field(0),
    (TagVariableInfo, "getNameFromAttribute", GET_STRING) => Op::Field(1),
    (TagVariableInfo, "getClassName", GET_STRING) => Op::Field(2),
    (TagVariableInfo, "getDeclare", "()Z") => Op::Field(3),
    (TagVariableInfo, "getScope", "()I") => Op::Field(4),
    (TagInfo, "<init>", BASIC | DISPLAY | DYNAMIC) => Op::TagInfoCall,
    (TagInfo, "getTagName", GET_STRING) => Op::Field(0),
    (TagInfo, "getTagClassName", GET_STRING) => Op::Field(1),
    (TagInfo, "getBodyContent", GET_STRING) => Op::Field(2),
    (TagInfo, "getInfoString", GET_STRING) => Op::Field(3),
    (TagInfo, "getTagLibrary", "()Ljakarta/servlet/jsp/tagext/TagLibraryInfo;") => Op::Field(4),
    (TagInfo, "setTagLibrary", "(Ljakarta/servlet/jsp/tagext/TagLibraryInfo;)V") => Op::StoreFields {start:4,count:1},
    (TagInfo, "getTagExtraInfo", EXTRA) => Op::Field(5),
    (TagInfo, "setTagExtraInfo", "(Ljakarta/servlet/jsp/tagext/TagExtraInfo;)V") => Op::StoreFields {start:5,count:1},
    (TagInfo, "getAttributes", "()[Ljakarta/servlet/jsp/tagext/TagAttributeInfo;") => Op::Field(6),
    (TagInfo, "getDisplayName", GET_STRING) => Op::Field(7),
    (TagInfo, "getSmallIcon", GET_STRING) => Op::Field(8),
    (TagInfo, "getLargeIcon", GET_STRING) => Op::Field(9),
    (TagInfo, "getTagVariableInfos", "()[Ljakarta/servlet/jsp/tagext/TagVariableInfo;") => Op::Field(10),
    (TagInfo, "hasDynamicAttributes", "()Z") => Op::Field(11),
    (TagInfo, "getVariableInfo", "(Ljakarta/servlet/jsp/tagext/TagData;)[Ljakarta/servlet/jsp/tagext/VariableInfo;") => Op::TagInfoCall,
    (TagInfo, "isValid", "(Ljakarta/servlet/jsp/tagext/TagData;)Z") => Op::TagInfoCall,
    (TagInfo, "validate", "(Ljakarta/servlet/jsp/tagext/TagData;)[Ljakarta/servlet/jsp/tagext/ValidationMessage;") => Op::TagInfoCall,
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    method: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let desc = method.descriptor.as_str();
    if method.name == "<init>" {
        let count = match desc {
            BASIC => 7,
            DISPLAY => 11,
            DYNAMIC => 12,
            _ => unreachable!(),
        };
        for field in 0..count {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::LocalGet(field + 1),
                set(class, field),
            ]);
        }
        // Only construction establishes the reverse link.
        c.extend([
            W::LocalGet(6),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(6),
            W::LocalGet(0),
            W::Call(virtual_method(
                class,
                TagExtraInfo,
                "setTagInfo",
                "(Ljakarta/servlet/jsp/tagext/TagInfo;)V",
                l,
            )?),
            W::End,
        ]);
        return Ok(vec![]);
    }
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_method(class, TagInfo, "getTagExtraInfo", EXTRA, l)?),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        if method.name == "isValid" {
            W::I32Const(1)
        } else {
            W::RefNull(NULL_REF)
        },
        W::Return,
        W::End,
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_method(class, TagExtraInfo, &method.name, desc, l)?),
    ]);
    Ok(vec![PAYLOAD])
}
