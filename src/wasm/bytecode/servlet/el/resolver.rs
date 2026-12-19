//! Property resolution by ELResolver. A null result can be a resolved value.
mod bean;
mod bean_name;
mod index;
mod invoke;
mod jsp_implicit;
mod jsp_import;
mod jsp_scoped;
mod jsp_not_found;
mod optional;
mod record;
mod static_field;
use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::concat::word};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::servlet) struct Resolver(pub(super) Class);

fn mirror<R: Read + Seek>(ty: Builtin, l: &mut Linker<R>) -> W<'static> {
    let id = l.classes.load_builtin(ty);
    W::Call(l.class_mirror(id).1)
}

fn fallback(name: &str, c: &mut Vec<W<'static>>) {
    match name {
        "setValue" => (),
        "isReadOnly" => c.push(W::I32Const(0)),
        _ => c.push(W::RefNull(NULL_REF)),
    }
}

impl Resolver {
    pub(in crate::wasm::bytecode::servlet) fn emit<R: Read + Seek>(
        self,
        class: u32,
        decl: &MethodRef,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if self.0 == JspImplicitResolver {
            return jsp_implicit::emit(class, &decl.name, l, c);
        }
        if self.0 == JspImportResolver {
            return jsp_import::emit(class, &decl.name, l, c);
        }
        if self.0 == JspScopedResolver {
            return jsp_scoped::emit(class, &decl.name, l, c);
        }
        if self.0 == JspNotFoundResolver {
            return jsp_not_found::emit(class, &decl.name, l, c);
        }
        if self.0 == ElBeanResolver {
            return bean::emit(class, &decl.name, l, c);
        }
        if self.0 == ElBeanNameELResolver {
            return bean_name::emit(class, &decl.name, l, c);
        }
        if self.0 == ElStaticFieldResolver {
            return static_field::emit(class, &decl.name, l, c);
        }
        if self.0 == ElRecordResolver {
            return record::emit(class, &decl.name, l, c);
        }
        if self.0 == ElOptionalResolver {
            return optional::emit(decl, l, c);
        }
        if self.0 == ElIndex {
            if decl.name == "findBeanMethod" {
                return crate::wasm::bytecode::beans::find_action(l, c);
            }
            if decl.name == "findStaticMember" {
                return crate::wasm::bytecode::beans::find_static_member(l, c);
            }
            if decl.name == "tryAssign" {
                return index::try_assign(class, l, c);
            }
            index::position(class, l, c)?;
            return Ok(vec![]);
        }
        if matches!(self.0, ElArrayResolver | ElListResolver) {
            return index::access(self.0 == ElArrayResolver, class, &decl.name, l, c);
        }
        if self.0 == ElCompositeResolver {
            return composite(class, decl, l, c);
        }
        let name = decl.name.as_str();
        let bundle = self.0 == ElBundleResolver;
        let common = name == "getCommonPropertyType";
        if !common {
            nonnull(1, l, c);
        }
        let base = if bundle {
            Builtin::Collections(C::ResourceBundle)
        } else {
            MAP
        };
        c.extend([
            mirror(base, l),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Class,
                "isInstance",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            W::If(BlockType::Empty),
        ]);
        if common {
            c.extend([
                mirror(
                    if bundle {
                        Builtin::String
                    } else {
                        Builtin::Object
                    },
                    l,
                ),
                W::Return,
            ]);
        } else {
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(virtual_call(
                    CONTEXT,
                    "setPropertyResolved",
                    "(Ljava/lang/Object;Ljava/lang/Object;)V",
                    l,
                )?),
            ]);
            match name {
                "getValue" if bundle => {
                    let string =
                        virtual_call(Builtin::Object, "toString", "()Ljava/lang/String;", l)?;
                    c.extend([
                        W::LocalGet(3),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::RefNull(NULL_REF),
                        W::Return,
                        W::End,
                    ]);
                    exceptions::open_catch(c);
                    c.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::Call(string),
                        W::Call(virtual_call(
                            base,
                            "getObject",
                            "(Ljava/lang/String;)Ljava/lang/Object;",
                            l,
                        )?),
                        W::Return,
                    ]);
                    exceptions::close_catch(c);
                    rethrow_unless(4, Builtin::MissingResourceException, l, c);
                    let marker = word("???", l);
                    c.extend([
                        W::Call(marker),
                        W::LocalGet(3),
                        W::Call(string),
                        W::Call(marker),
                        W::Call(l.concatenate_strings(3)),
                        W::Return,
                    ]);
                }
                "getValue" => c.extend([
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        MAP,
                        "get",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::Return,
                ]),
                "getType" | "isReadOnly" => {
                    if bundle {
                        c.push(W::I32Const(1));
                    } else {
                        c.extend(get(class, 0, 0));
                        c.extend([
                            W::If(BlockType::Result(ValType::I32)),
                            W::I32Const(1),
                            W::Else,
                            W::LocalGet(2),
                            W::Call(virtual_call(
                                Builtin::Object,
                                "getClass",
                                "()Ljava/lang/Class;",
                                l,
                            )?),
                            mirror(Builtin::Collections(C::UnmodifiableMap), l),
                            W::RefEq,
                            W::End,
                        ]);
                    }
                    if name == "getType" {
                        c.extend([
                            W::If(BlockType::Result(PAYLOAD)),
                            W::RefNull(NULL_REF),
                            W::Else,
                            mirror(Builtin::Object, l),
                            W::End,
                        ]);
                    }
                    c.push(W::Return);
                }
                "setValue" => {
                    let error = l.exception(Builtin::Servlet(ElPropertyNotWritableException));
                    if !bundle {
                        c.extend(get(class, 0, 0));
                        c.push(W::If(BlockType::Empty));
                    }
                    exceptions::throw_new_with_detail(
                        error,
                        [
                            W::Call(word("ELResolver not writable for type [", l)),
                            W::LocalGet(2),
                            W::Call(virtual_call(
                                Builtin::Object,
                                "getClass",
                                "()Ljava/lang/Class;",
                                l,
                            )?),
                            W::Call(virtual_call(
                                Builtin::Class,
                                "getName",
                                "()Ljava/lang/String;",
                                l,
                            )?),
                            W::Call(word("]", l)),
                            W::Call(l.concatenate_strings(3)),
                        ],
                        c,
                    );
                    if !bundle {
                        c.push(W::End);
                        exceptions::open_catch(c);
                        c.extend([
                            W::LocalGet(2),
                            W::LocalGet(3),
                            W::LocalGet(4),
                            W::Call(virtual_call(
                                MAP,
                                "put",
                                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                                l,
                            )?),
                            W::Drop,
                            W::Return,
                        ]);
                        exceptions::close_catch(c);
                        rethrow_unless(5, Builtin::UnsupportedOperationException, l, c);
                        c.extend([
                            W::LocalGet(5),
                            W::Call(virtual_call(
                                Builtin::Object,
                                "toString",
                                "()Ljava/lang/String;",
                                l,
                            )?),
                            W::LocalSet(4),
                        ]);
                        c.extend(exceptions::new_throwable(
                            error,
                            W::LocalGet(5),
                            W::LocalGet(4),
                            true,
                        ));
                        c.push(W::Throw(exceptions::TAG));
                    }
                }
                _ => unreachable!(),
            }
        }
        c.push(W::End);
        if !bundle && name == "isReadOnly" {
            c.extend(get(class, 0, 0));
        } else {
            fallback(name, c);
        }
        Ok(
            if (bundle && name == "getValue") || (!bundle && name == "setValue") {
                vec![PAYLOAD]
            } else {
                vec![]
            },
        )
    }
}

// Keep the application exception as the direct cause of ELException.
fn invocation_failure<R: Read + Seek>(
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    rethrow_unless(slot, Builtin::ReflectiveOperationException, l, c);
    c.extend([
        W::LocalGet(slot),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::InvocationTargetException),
        )),
        W::If(BlockType::Empty),
        W::LocalGet(slot),
        W::Call(virtual_call(
            Builtin::InvocationTargetException,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        W::LocalSet(slot),
        W::End,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::Servlet(ElException)),
        W::LocalGet(slot),
        W::RefNull(NULL_REF),
        true,
    ));
    c.push(W::Throw(exceptions::TAG));
    Ok(())
}

fn rethrow_unless<R: Read + Seek>(
    slot: u32,
    ty: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::LocalTee(slot),
        W::RefTestNonNull(HeapType::Concrete(l.builtin_instance(ty))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(slot),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
}

fn composite<R: Read + Seek>(
    class: u32,
    decl: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = decl.name.as_str();
    if name == "add" {
        nonnull(1, l, c);
        collection(class, 0, C::ArrayList, l, c)?;
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?),
            W::Drop,
        ]);
        return Ok(vec![]);
    }
    let common = name == "getCommonPropertyType";
    let index = match name {
        "invoke" => 6,
        "setValue" => 5,
        "getCommonPropertyType" => 3,
        _ => 4,
    };
    let limit = index + 1;
    let value = index + 2;
    let best = index + 3;
    if !common {
        c.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::Call(virtual_call(CONTEXT, "setPropertyResolved", "(Z)V", l)?),
        ]);
    }
    c.extend(get(class, 0, 0));
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    // New registrations inside a callback only affect the next resolution.
    c.extend(get(class, 0, 0));
    c.extend([
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::LocalSet(limit),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(limit),
        W::I32GeU,
        W::BrIf(1),
    ]);
    c.extend(get(class, 0, 0));
    c.extend([
        W::LocalGet(index),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
    ]);
    c.extend((1..index).map(W::LocalGet));
    c.push(W::Call(virtual_call(
        Builtin::Servlet(ElResolver),
        name,
        &decl.descriptor,
        l,
    )?));
    let mut locals = vec![ValType::I32, ValType::I32];
    if name != "setValue" {
        c.push(W::LocalSet(value));
        locals.push(if name == "isReadOnly" {
            ValType::I32
        } else {
            PAYLOAD
        });
    }
    if common {
        locals.push(PAYLOAD);
        c.extend([
            W::LocalGet(value),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(best),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(best),
            W::LocalGet(value),
            W::Call(virtual_call(
                Builtin::Class,
                "isAssignableFrom",
                "(Ljava/lang/Class;)Z",
                l,
            )?),
            W::End,
            W::If(BlockType::Empty),
            W::LocalGet(value),
            W::LocalSet(best),
            W::End,
            W::End,
        ]);
    } else {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(CONTEXT, "isPropertyResolved", "()Z", l)?),
            W::If(BlockType::Empty),
        ]);
        if name != "setValue" {
            c.push(W::LocalGet(value));
        }
        c.extend([W::Return, W::End]);
    }
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if common {
        c.push(W::LocalGet(best));
    } else {
        fallback(name, c);
    }
    Ok(locals)
}
