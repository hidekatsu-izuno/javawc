//! JSP helpers for request and application attributes with runtime types.
use super::{Code, Pool, Result, STRING, StackMap, Type, interface, literal, skip, string_method};

const ARRAY: &str = "java/lang/reflect/Array";
const BUILDER: &str = "java/lang/StringBuilder";

pub(super) fn emit(pool: &mut Pool, code: &mut Code, locals: &[Type], name: &str) -> Result<()> {
    let empty = name == "empty";
    code.op(&[0x2a], 0, 1)?;
    let mut missing = Code::default();
    if name == "join" {
        literal(pool, &mut missing, "")?;
        missing.op(&[0xb0], 1, 0)?;
    } else {
        missing.op(&[if empty { 0x04 } else { 0x03 }], 0, 1)?;
        missing.op(&[0xac], 1, 0)?;
    }
    skip(code, 0xc7, locals, missing)?; // ifnonnull
    if name == "join" {
        return join(pool, code, locals);
    }

    for owner in [STRING, "java/util/Collection", "java/util/Map"] {
        let class = pool.class(owner)?;
        code.op(&[0x2a], 0, 1)?;
        code.indexed(0xc1, class, 1, 1)?; // instanceof
        let mut matched = Code::default();
        matched.op(&[0x2a], 0, 1)?;
        matched.indexed(0xc0, class, 1, 1)?;
        let (method, desc) = if empty {
            ("isEmpty", "()Z")
        } else if owner == STRING {
            ("length", "()I")
        } else {
            ("size", "()I")
        };
        if owner == STRING {
            string_method(pool, &mut matched, method, desc, 1)?;
        } else {
            interface(&mut matched, pool.member(11, owner, method, desc)?, 1, 1)?;
        }
        matched.op(&[0xac], 1, 0)?;
        skip(code, 0x99, locals, matched)?;
    }
    if empty {
        // EL tests Object[] only. Primitive arrays and iterators are not empty.
        let array = pool.class("[Ljava/lang/Object;")?;
        code.op(&[0x2a], 0, 1)?;
        code.indexed(0xc1, array, 1, 1)?;
        let mut matched = Code::default();
        matched.op(&[0x2a], 0, 1)?;
        matched.indexed(0xc0, array, 1, 1)?;
        matched.op(&[0xbe], 1, 1)?;
        let mut zero = Code::default();
        zero.op(&[0x04], 0, 1)?;
        zero.op(&[0xac], 1, 0)?;
        skip(&mut matched, 0x9a, locals, zero)?;
        // Both a non-array and a nonempty array fall through to false.
        skip(code, 0x99, locals, matched)?;
        code.op(&[0x03], 0, 1)?;
    } else {
        for (owner, has, next) in [
            ("java/util/Iterator", "hasNext", "next"),
            ("java/util/Enumeration", "hasMoreElements", "nextElement"),
        ] {
            let class = pool.class(owner)?;
            code.op(&[0x2a], 0, 1)?;
            code.indexed(0xc1, class, 1, 1)?;
            let mut matched = Code::default();
            matched.op(&[0x03, 0x3c], 0, 0)?; // counter = 0
            let loop_locals = [locals[0], Type::Integer];
            let start = loop_head(&mut matched, &loop_locals);
            matched.op(&[0x2a], 0, 1)?;
            matched.indexed(0xc0, class, 1, 1)?;
            interface(&mut matched, pool.member(11, owner, has, "()Z")?, 1, 1)?;
            let mut done = Code::default();
            done.op(&[0x1b], 0, 1)?;
            done.op(&[0xac], 1, 0)?;
            skip(&mut matched, 0x9a, &loop_locals, done)?;
            matched.op(&[0x2a], 0, 1)?;
            matched.indexed(0xc0, class, 1, 1)?;
            interface(
                &mut matched,
                pool.member(11, owner, next, "()Ljava/lang/Object;")?,
                1,
                1,
            )?;
            matched.op(&[0x57, 0x84, 1, 1], 1, 0)?;
            repeat(&mut matched, start)?;
            skip(code, 0x99, locals, matched)?;
        }
        array_length(pool, code)?;
    }
    code.op(&[0xac], 1, 0)
}

fn array_length(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.op(&[0x2a], 0, 1)?;
    code.indexed(
        0xb8,
        pool.member(10, ARRAY, "getLength", "(Ljava/lang/Object;)I")?,
        1,
        1,
    )
}

fn loop_head(code: &mut Code, locals: &[Type]) -> usize {
    let offset = code.position();
    code.add_frames(vec![StackMap {
        offset,
        locals: locals.to_vec(),
        stack: vec![],
    }]);
    offset
}

fn repeat(code: &mut Code, start: usize) -> Result<()> {
    let delta = i16::try_from(start as isize - code.position() as isize)?;
    let [hi, lo] = delta.to_be_bytes();
    code.op(&[0xa7, hi, lo], 0, 0)
}

fn join(pool: &mut Pool, code: &mut Code, locals: &[Type]) -> Result<()> {
    // String[] already has the formal JSTL argument type. Other arrays need
    // element-wise EL coercion, including boxing primitive array elements.
    let strings = pool.class("[Ljava/lang/String;")?;
    code.op(&[0x2a], 0, 1)?;
    code.indexed(0xc1, strings, 1, 1)?;
    let mut direct = Code::default();
    direct.op(&[0x2b, 0x2a], 0, 2)?;
    direct.indexed(0xc0, strings, 1, 1)?;
    direct.indexed(
        0xb8,
        pool.member(
            10,
            STRING,
            "join",
            "(Ljava/lang/CharSequence;[Ljava/lang/CharSequence;)Ljava/lang/String;",
        )?,
        2,
        1,
    )?;
    direct.op(&[0xb0], 1, 0)?;
    skip(code, 0x99, locals, direct)?;

    let builder = pool.class(BUILDER)?;
    code.indexed(0xbb, builder, 0, 1)?;
    code.op(&[0x59], 1, 2)?;
    code.indexed(0xb7, pool.member(10, BUILDER, "<init>", "()V")?, 1, 0)?;
    code.op(&[0x4d], 1, 0)?;
    code.op(&[0x03], 0, 1)?;
    code.op(&[0x3e], 1, 0)?;
    let state = [locals[0], locals[1], Type::Object(builder), Type::Integer];
    let start = loop_head(code, &state);
    array_length(pool, code)?;
    code.op(&[0x1d], 0, 1)?;
    code.op(&[0x64], 2, 1)?; // remaining = length - index
    let mut done = Code::default();
    done.op(&[0x2c], 0, 1)?;
    done.indexed(
        0xb6,
        pool.member(10, BUILDER, "toString", "()Ljava/lang/String;")?,
        1,
        1,
    )?;
    done.op(&[0xb0], 1, 0)?;
    skip(code, 0x9a, &state, done)?;

    let append = pool.member(
        10,
        BUILDER,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
    )?;
    code.op(&[0x1d], 0, 1)?;
    let mut delimiter = Code::default();
    delimiter.op(&[0x2c, 0x2b], 0, 2)?;
    delimiter.indexed(0xb6, append, 2, 1)?;
    delimiter.op(&[0x57], 1, 0)?;
    skip(code, 0x99, &state, delimiter)?;
    code.op(&[0x2c, 0x2a, 0x1d], 0, 3)?;
    code.indexed(
        0xb8,
        pool.member(10, ARRAY, "get", "(Ljava/lang/Object;I)Ljava/lang/Object;")?,
        2,
        1,
    )?;
    literal(pool, code, "")?;
    code.indexed(
        0xb8,
        pool.member(
            10,
            "java/util/Objects",
            "toString",
            "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;",
        )?,
        2,
        1,
    )?;
    code.indexed(0xb6, append, 2, 1)?;
    code.op(&[0x57, 0x84, 3, 1], 1, 0)?;
    repeat(code, start)
}
