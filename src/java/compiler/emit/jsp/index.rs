//! EL subscripts preserve map key types and box array elements only on access.
use super::{
    Code, Helpers, Pool, Value, VerificationType as Type, frame, functions::skip, interface,
};
use anyhow::Result;

pub(super) const READ: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const INDEX: &str = "(Ljava/lang/Object;)I";
const LIST: &str = "java/util/List";
const ARRAY: &str = "java/lang/reflect/Array";

impl Helpers<'_> {
    pub(super) fn indexed_value(
        &mut self,
        pool: &mut Pool,
        code: &mut Code,
        base: &Value,
        key: &Value,
    ) -> Result<()> {
        if matches!(
            key,
            Value::Integer(_)
                | Value::Literal(_)
                | Value::Boolean(_)
                | Value::Null
                | Value::Double(_)
        ) {
            base.emit_raw(pool, code, self)?;
            key.emit_raw(pool, code, self)?;
            return self.call(pool, code, "readIndex", READ, 2);
        }
        self.when_present(pool, code, base, key, false, |helpers, pool, code| {
            if super::property::indexed_read(helpers, pool, code, base, key)? {
                return Ok(());
            }
            helpers.call(pool, code, "readIndex", READ, 2)
        })
    }
}

pub(super) fn read(
    pool: &mut Pool,
    code: &mut Code,
    locals: &mut Vec<Type>,
    bean_page: Option<&str>,
) -> Result<()> {
    code.op(&[0x2a], 0, 1)?;
    code.op(&[0xc7, 0, 5], 1, 0)?;
    code.op(&[0x01, 0xb0], 0, 0)?;
    frame(code, locals);
    code.op(&[0x2b], 0, 1)?;
    code.op(&[0xc7, 0, 5], 1, 0)?;
    code.op(&[0x01, 0xb0], 0, 0)?;
    frame(code, locals);
    let map = "java/util/Map";
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class(map)?, 1, 1)?;
    let mut found = Code::default();
    found.op(&[0x2a], 0, 1)?;
    found.indexed(0xc0, pool.class(map)?, 1, 1)?;
    found.op(&[0x2b], 0, 1)?;
    interface(
        &mut found,
        pool.member(11, map, "get", "(Ljava/lang/Object;)Ljava/lang/Object;")?,
        2,
        1,
    )?;
    found.op(&[0xb0], 1, 0)?;
    skip(code, 0x99, locals, found)?;
    super::messages::read_entry(pool, code, locals)?;
    super::iteration::read_status(pool, code, locals, None)?;

    if let Some(page) = bean_page {
        // A scoped variable can be rebound. Lists and arrays still use
        // positional indexing, and maps above retain the original key.
        code.op(&[0x2a], 0, 1)?;
        code.indexed(0xc1, pool.class(LIST)?, 1, 1)?;
        code.op(&[0x2a], 0, 1)?;
        code.indexed(
            0xb6,
            pool.member(10, "java/lang/Object", "getClass", "()Ljava/lang/Class;")?,
            1,
            1,
        )?;
        code.indexed(
            0xb6,
            pool.member(10, "java/lang/Class", "isArray", "()Z")?,
            1,
            1,
        )?;
        code.op(&[0x80], 2, 1)?;
        let mut property = Code::default();
        property.op(&[0x2a, 0x2b], 0, 2)?;
        property.indexed(
            0xb8,
            pool.member(
                10,
                "java/lang/String",
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
            )?,
            1,
            1,
        )?;
        property.indexed(
            0xb8,
            pool.member(10, page, "readProperty", super::property::READ)?,
            2,
            1,
        )?;
        property.op(&[0xb0], 1, 0)?;
        skip(code, 0x9a, locals, property)?;
    }

    code.op(&[0x2b], 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(10, "javawc/internal/ElIndex", "position", INDEX)?,
        1,
        1,
    )?;
    code.op(&[0x3d], 1, 0)?;
    locals.push(Type::Integer);
    code.op(&[0x1c], 0, 1)?;
    code.op(&[0x9c, 0, 5], 1, 0)?;
    code.op(&[0x01, 0xb0], 0, 0)?;
    frame(code, locals);
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, pool.class(LIST)?, 1, 1)?;
    let mut list = Code::default();
    element(pool, &mut list, locals, true)?;
    skip(code, 0x99, locals, list)?;
    element(pool, code, locals, false)
}

fn element(pool: &mut Pool, code: &mut Code, locals: &[Type], list: bool) -> Result<()> {
    code.op(&[0x1c, 0x2a], 0, 2)?;
    if list {
        code.indexed(0xc0, pool.class(LIST)?, 1, 1)?;
        interface(code, pool.member(11, LIST, "size", "()I")?, 1, 1)?;
    } else {
        code.indexed(
            0xb8,
            pool.member(10, ARRAY, "getLength", "(Ljava/lang/Object;)I")?,
            1,
            1,
        )?;
    }
    code.op(&[0xa1, 0, 5], 2, 0)?;
    code.op(&[0x01, 0xb0], 0, 0)?;
    frame(code, locals);
    code.op(&[0x2a], 0, 1)?;
    if list {
        code.indexed(0xc0, pool.class(LIST)?, 1, 1)?;
        code.op(&[0x1c], 0, 1)?;
        interface(
            code,
            pool.member(11, LIST, "get", "(I)Ljava/lang/Object;")?,
            2,
            1,
        )?;
    } else {
        code.op(&[0x1c], 0, 1)?;
        code.indexed(
            0xb8,
            pool.member(10, ARRAY, "get", "(Ljava/lang/Object;I)Ljava/lang/Object;")?,
            2,
            1,
        )?;
    }
    code.op(&[0xb0], 1, 0)
}
