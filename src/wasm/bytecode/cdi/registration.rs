//! Read registration metadata from the build extension store without instantiating beans.
use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{boxing::Primitive, link::NULL_REF},
};

pub(super) fn emit<R: Read + Seek>(
    owner: Class,
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let info = l.import(Import::CdiTargetInfo);
    let query = |key, c: &mut Vec<W<'static>>| {
        field(class, 0, 0, c);
        c.extend([W::I32Const(key), W::Call(info)]);
    };
    if owner == BuildObserverInfo && matches!(name, "bean" | "observerMethod" | "eventParameter") {
        // A synthetic observer has no Java observer method or injection point.
        query(5, c);
        c.extend([W::If(E), W::RefNull(NULL_REF), W::Return, W::End]);
    }
    match (owner, name) {
        (BuildInterceptorInfo, "intercepts") => {
            query(22, c);
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
                W::I32ShrU,
                W::I32Const(1),
                W::I32And,
            ]);
        }
        (BuildInterceptorInfo, "asInterceptor") => c.push(W::LocalGet(0)),
        (BuildInterceptorInfo, "isInterceptor") => c.push(W::I32Const(1)),
        (BuildObserverInfo, "priority") => query(19, c),
        (BuildObserverInfo, "isAsync") => query(17, c),
        (BuildObserverInfo, "reception" | "transactionPhase") => {
            use crate::wasm::bytecode::{cdievent::Class as Event, enums};
            let reception = name == "reception";
            let kind = Builtin::CdiEvent(if reception {
                Event::Reception
            } else {
                Event::TransactionPhase
            });
            enums::values(kind, l, c)?;
            if reception {
                query(18, c);
                // Reception declares IF_EXISTS before ALWAYS.
                c.push(W::I32Eqz);
            } else {
                query(20, c);
            }
            c.push(W::ArrayGet(l.classes.load(&format!("[L{};", kind.name()))?));
        }
        (BuildObserverInfo, "bean") => {
            field(class, 0, 0, c);
            c.push(W::StructNew(l.builtin_instance(B(BuildBeanInfo))));
        }
        (BuildObserverInfo, "observerMethod" | "eventParameter") => {
            let (key, target) = if name == "observerMethod" {
                (14, BuildMethodInfo)
            } else {
                (15, BuildParameterInfo)
            };
            query(key, c);
            c.push(W::StructNew(l.builtin_instance(B(target))));
        }
        (BuildObserverInfo, "eventType") => {
            query(21, c);
            c.push(W::If(BlockType::Result(PAYLOAD)));
            query(16, c);
            c.extend([
                W::StructNew(l.builtin_instance(B(BuildParameterizedType))),
                W::Else,
            ]);
            query(16, c);
            c.extend([W::StructNew(l.builtin_instance(B(BuildClassType))), W::End]);
        }
        (BuildAnnotationInfo | BuildClassType, "declaration")
        | (BuildParameterizedType, "genericClass") => {
            let target = if owner != BuildParameterizedType {
                BuildClassInfo
            } else {
                BuildClassType
            };
            field(class, 0, 0, c);
            c.push(W::StructNew(l.builtin_instance(B(target))));
        }
        (BuildScopeInfo, "isNormal") => query(7, c),
        (BuildScopeInfo, "annotation" | "name")
        | (BuildBeanInfo | BuildInterceptorInfo | BuildObserverInfo, "declaringClass") => {
            query(if owner == BuildScopeInfo { 12 } else { 11 }, c);
            c.push(W::StructNew(l.builtin_instance(B(BuildClassInfo))));
            if name == "name" {
                c.push(W::Call(virtual_call(
                    Builtin::CdiSpi(spi::Class::ModelClassInfo),
                    "name",
                    "()Ljava/lang/String;",
                    l,
                )?));
            }
        }
        (_, "scope") => {
            field(class, 0, 0, c);
            c.push(W::StructNew(l.builtin_instance(B(BuildScopeInfo))));
        }
        (_, "isClassBean" | "isProducerMethod" | "isProducerField") => {
            query(6, c);
            let kind = match name {
                "isClassBean" => 0,
                "isProducerMethod" => 1,
                _ => 2,
            };
            c.extend([W::I32Const(kind), W::I32Eq]);
        }
        (_, "producerMethod" | "producerField") => {
            let (kind, target) = if name == "producerMethod" {
                (1, BuildMethodInfo)
            } else {
                (2, BuildFieldInfo)
            };
            query(6, c);
            c.extend([
                W::I32Const(kind),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            query(13, c);
            c.extend([
                W::StructNew(l.builtin_instance(B(target))),
                W::Else,
                W::RefNull(NULL_REF),
                W::End,
            ]);
        }
        (BuildBeanInfo | BuildObserverInfo, "isSynthetic") => query(5, c),
        (_, "isSynthetic" | "isInterceptor") => c.push(W::I32Const(0)),
        (_, "isAlternative") => query(8, c),
        (_, "priority") => {
            query(10, c);
            c.push(W::If(BlockType::Result(PAYLOAD)));
            query(9, c);
            c.extend([
                W::Call(l.wrapper_factory(Primitive::Int)),
                W::Else,
                W::RefNull(NULL_REF),
                W::End,
            ]);
        }
        _ => unreachable!(),
    }
    Ok(())
}
