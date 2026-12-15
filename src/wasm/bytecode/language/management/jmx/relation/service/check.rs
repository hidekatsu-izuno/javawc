//! RoleStatus codes are observable. Keep checks in order and only translate
//! exceptions from the two lookups that have a corresponding status code.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;
const REL_TYPE: u32 = 4;
const ROLE_NAME: u32 = 5;
const VALUES: u32 = 6;
const INFO: u32 = 7;
const EXPECTED: u32 = 8;
const CURSOR: u32 = 9;
const OBJECT: u32 = 10;
const ERROR: u32 = 11;
const SIZE: u32 = 12;
const ITER: Builtin = Builtin::Collections(collections::Class::Iterator);
const ROLE_INFO: Builtin = builtin(RoleInfo);

fn fail_if(status: i32, box_int: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::If(BlockType::Empty),
        W::I32Const(status),
        W::Call(box_int),
        W::Return,
        W::End,
    ]);
}

fn catch_status<R: Read + Seek>(
    error: Builtin,
    status: i32,
    box_int: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    // Jump over the handler to the end of the enclosing empty block.
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalTee(ERROR));
    let id = l.classes.load_builtin(error);
    l.type_test(id, c);
    fail_if(status, box_int, c);
    c.extend([W::LocalGet(ERROR), W::Throw(exceptions::TAG), W::End]);
}

pub(super) fn emit<R: Read + Seek>(
    write: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let box_int = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "valueOf",
        "(I)Ljava/lang/Integer;",
        l,
    )?;
    let args = if write { 4 } else { 3 };
    for arg in 1..args {
        required(arg, INVALID, l, c);
    }
    field(class, TYPES, 0, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(MAP, "get", GET, l)?),
        W::LocalTee(REL_TYPE),
        W::RefIsNull,
    ]);
    types::named_error(
        RelationTypeNotFoundException,
        "No relation type created in the Relation Service with the name ",
        2,
        ERROR,
        l,
        c,
    );
    c.push(W::LocalGet(1));
    if write {
        c.extend([
            W::Call(virtual_call(builtin(Role), "getRoleName", STR, l)?),
            W::LocalSet(ROLE_NAME),
            W::LocalGet(1),
            W::Call(virtual_call(builtin(Role), "getRoleValue", ALL, l)?),
            W::LocalSet(VALUES),
        ]);
    } else {
        c.push(W::LocalSet(ROLE_NAME));
    }
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(REL_TYPE),
        W::LocalGet(ROLE_NAME),
        W::Call(virtual_call(TYPE, "getRoleInfo", types::GET, l)?),
        W::LocalSet(INFO),
    ]);
    catch_status(builtin(RoleInfoNotFoundException), 1, box_int, l, c);
    required(ROLE_NAME, INVALID, l, c);
    required(INFO, INVALID, l, c);
    if write {
        required(VALUES, INVALID, l, c);
    }
    c.extend([
        W::LocalGet(ROLE_NAME),
        W::LocalGet(INFO),
        W::Call(virtual_call(ROLE_INFO, "getName", STR, l)?),
        W::Call(l.string_equals()),
        W::I32Eqz,
    ]);
    fail_if(1, box_int, c);
    if write {
        // Initialization skips the writable flag only. Cardinality and all
        // ObjectName references still have to satisfy the role definition.
        c.extend([
            W::LocalGet(3),
            W::Call(virtual_call(
                Builtin::Wrapper(Primitive::Boolean),
                "booleanValue",
                "()Z",
                l,
            )?),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(INFO),
            W::Call(virtual_call(ROLE_INFO, "isWritable", "()Z", l)?),
            W::I32Eqz,
        ]);
        fail_if(3, box_int, c);
        c.extend([
            W::End,
            W::LocalGet(VALUES),
            W::Call(virtual_call(LIST, "size", "()I", l)?),
            W::LocalSet(SIZE),
        ]);
        for (method, status) in [("checkMinDegree", 4), ("checkMaxDegree", 5)] {
            c.extend([
                W::LocalGet(INFO),
                W::LocalGet(SIZE),
                W::Call(virtual_call(ROLE_INFO, method, "(I)Z", l)?),
                W::I32Eqz,
            ]);
            fail_if(status, box_int, c);
        }
        c.extend([
            W::LocalGet(INFO),
            W::Call(virtual_call(ROLE_INFO, "getRefMBeanClassName", STR, l)?),
            W::LocalSet(EXPECTED),
            W::LocalGet(VALUES),
            W::Call(virtual_call(LIST, "iterator", "()Ljava/util/Iterator;", l)?),
            W::LocalSet(CURSOR),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "next", ITEM, l)?),
        ]);
        let object_name = l.classes.load_builtin(super::super::super::super::NAME);
        l.checked_cast(object_name, OBJECT, c);
        c.push(W::RefIsNull);
        fail_if(7, box_int, c);
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
        field(class, SERVER, 0, c);
        c.push(W::LocalSet(ERROR));
        nonnull(ERROR, l, c);
        c.extend([
            W::LocalGet(ERROR),
            W::LocalGet(OBJECT),
            W::LocalGet(EXPECTED),
            W::Call(virtual_call(
                jmx(Jmx::Server),
                "isInstanceOf",
                "(Ljavax/management/ObjectName;Ljava/lang/String;)Z",
                l,
            )?),
            W::I32Eqz,
        ]);
        fail_if(6, box_int, c);
        catch_status(jmx(Jmx::InstanceNotFound), 7, box_int, l, c);
        c.extend([W::Br(0), W::End, W::End]);
    } else {
        c.extend([
            W::LocalGet(INFO),
            W::Call(virtual_call(ROLE_INFO, "isReadable", "()Z", l)?),
            W::I32Eqz,
        ]);
        fail_if(2, box_int, c);
    }
    c.extend([W::I32Const(0), W::Call(box_int)]);
    let mut locals = vec![PAYLOAD; (SIZE - args) as usize];
    if write {
        locals.push(INT);
    }
    Ok(locals)
}
