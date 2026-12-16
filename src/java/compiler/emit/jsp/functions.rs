//! JSTL functions on the string-valued subset of EL. Split results stay
//! typed until consumed by join or length.
use super::super::classfile::{StackMap, VerificationType as Type};
use super::{Code, Member, Pool, Value, interface, literal};
use crate::java::classfile::{PRIVATE, STATIC};
use anyhow::{Result, bail, ensure};

const STRING: &str = "java/lang/String";
const UNARY: &str = "()Ljava/lang/String;";
const BINARY: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
const REPLACE: &str = "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;";

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Function {
    Upper,
    Lower,
    Trim,
    Length,
    Index,
    Starts,
    Ends,
    Contains,
    IgnoreCase,
    Before,
    After,
    Substring,
    Replace,
    Split,
    Join,
}

impl Value {
    pub(crate) fn function(name: &str, mut args: Vec<Value>) -> Result<Self> {
        use Function::*;
        let (function, count) = match name {
            "escapeXml" => {
                ensure!(
                    args.len() == 1 && !args[0].tokens(),
                    "invalid escapeXml argument"
                );
                return Ok(Self::Output {
                    value: Box::new(args.remove(0)),
                    default: None,
                    escape: true,
                });
            }
            "toUpperCase" => (Upper, 1),
            "toLowerCase" => (Lower, 1),
            "trim" => (Trim, 1),
            "length" => (Length, 1),
            "indexOf" => (Index, 2),
            "startsWith" => (Starts, 2),
            "endsWith" => (Ends, 2),
            "contains" => (Contains, 2),
            "containsIgnoreCase" => (IgnoreCase, 2),
            "substringBefore" => (Before, 2),
            "substringAfter" => (After, 2),
            "substring" => (Substring, 3),
            "replace" => (Replace, 3),
            "split" => (Split, 2),
            "join" => (Join, 2),
            _ => bail!("unsupported JSTL function {name}"),
        };
        ensure!(args.len() == count, "JSTL {name} expects {count} arguments");
        ensure!(
            !args[1..].iter().any(Value::tokens)
                && match function {
                    Join => args[0].tokens() || args[0].object_property(),
                    Length => true,
                    _ => !args[0].tokens(),
                },
            "invalid split result in JSTL {name}"
        );
        Ok(Self::Function(function, args))
    }

    pub(crate) fn tokens(&self) -> bool {
        matches!(self, Self::Function(Function::Split, _))
    }
}

pub(super) struct Helpers<'a> {
    pub name: &'a str,
    pub methods: Vec<Member>,
}

impl Function {
    pub(super) fn emit(
        self,
        args: &[Value],
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
    ) -> Result<()> {
        use Function::*;
        if args[0].object_property() && matches!(self, Length | Join) {
            args[0].emit_property(pool, code)?;
            if self == Length {
                helpers.call(pool, code, "length", "(Ljava/lang/Object;)I", 1)?;
                return number(pool, code);
            }
            args[1].emit(pool, code, helpers)?;
            return helpers.call(
                pool,
                code,
                "join",
                "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;",
                2,
            );
        }
        for (i, arg) in args.iter().enumerate() {
            arg.emit(pool, code, helpers)?;
            if self == IgnoreCase {
                string_method(pool, code, "toUpperCase", UNARY, 1)?;
            }
            if self == Substring && i > 0 {
                // EL converts missing/empty numeric arguments to zero.
                helpers.call(pool, code, "index", "(Ljava/lang/String;)I", 1)?;
            }
        }
        let (method, desc) =
            match self {
                Upper => ("toUpperCase", UNARY),
                Lower => ("toLowerCase", UNARY),
                Trim => ("trim", UNARY),
                Length if args[0].tokens() => {
                    interface(
                        code,
                        pool.member(11, "java/util/List", "size", "()I")?,
                        1,
                        1,
                    )?;
                    return number(pool, code);
                }
                Length => ("length", "()I"),
                Index => ("indexOf", "(Ljava/lang/String;)I"),
                Starts => ("startsWith", "(Ljava/lang/String;)Z"),
                Ends => ("endsWith", "(Ljava/lang/String;)Z"),
                Contains | IgnoreCase => ("contains", "(Ljava/lang/CharSequence;)Z"),
                Before => return helpers.call(pool, code, "before", BINARY, 2),
                After => return helpers.call(pool, code, "after", BINARY, 2),
                Replace => return helpers.call(
                    pool,
                    code,
                    "replace",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                    3,
                ),
                Substring => {
                    return helpers.call(
                        pool,
                        code,
                        "substring",
                        "(Ljava/lang/String;II)Ljava/lang/String;",
                        3,
                    );
                }
                Split => {
                    return helpers.call(
                        pool,
                        code,
                        "split",
                        "(Ljava/lang/String;Ljava/lang/String;)Ljava/util/List;",
                        2,
                    );
                }
                Join => {
                    code.op(&[0x5f], 2, 2)?; // String.join takes the delimiter first
                    return code.indexed(
                        0xb8,
                        pool.member(
                            10,
                            STRING,
                            "join",
                            "(Ljava/lang/CharSequence;Ljava/lang/Iterable;)Ljava/lang/String;",
                        )?,
                        2,
                        1,
                    );
                }
            };
        string_method(pool, code, method, desc, args.len() as u16)?;
        if desc.ends_with('I') {
            number(pool, code)?;
        } else if desc.ends_with('Z') {
            code.indexed(
                0xb8,
                pool.member(10, "java/lang/Boolean", "toString", "(Z)Ljava/lang/String;")?,
                1,
                1,
            )?;
        }
        Ok(())
    }
}

fn number(pool: &mut Pool, code: &mut Code) -> Result<()> {
    code.indexed(
        0xb8,
        pool.member(10, "java/lang/Integer", "toString", "(I)Ljava/lang/String;")?,
        1,
        1,
    )
}

fn string_method(
    pool: &mut Pool,
    code: &mut Code,
    name: &str,
    desc: &str,
    args: u16,
) -> Result<()> {
    code.indexed(0xb6, pool.member(10, STRING, name, desc)?, args, 1)
}

// Each branch skips a small block which either returns or updates a local.
// The operand stack is empty at the join, irrespective of the enclosing EL.
fn skip(code: &mut Code, opcode: u8, locals: &[Type], block: Code) -> Result<()> {
    let [hi, lo] = i16::try_from(block.position() + 3)?.to_be_bytes();
    code.op(&[opcode, hi, lo], 1, 0)?;
    code.append(block)?;
    code.add_frames(vec![StackMap {
        offset: code.position(),
        locals: locals.to_vec(),
        stack: vec![],
    }]);
    Ok(())
}

impl Helpers<'_> {
    pub(super) fn call(
        &mut self,
        pool: &mut Pool,
        code: &mut Code,
        name: &str,
        desc: &str,
        count: u16,
    ) -> Result<()> {
        if !self.methods.iter().any(|method| method.name == name) {
            self.methods.push(helper(pool, name, desc, count)?);
        }
        code.indexed(0xb8, pool.member(10, self.name, name, desc)?, count, 1)
    }
}

fn helper(pool: &mut Pool, name: &str, desc: &str, count: u16) -> Result<Member> {
    let mut code = Code::default();
    let mut locals = vec![Type::Object(pool.class(STRING)?); count as usize];
    let mut fallback = Code::default();
    match name {
        "length" | "empty" | "join" => {
            locals[0] = Type::Object(pool.class("java/lang/Object")?);
            objects::emit(pool, &mut code, &locals, name)?;
        }
        "index" => {
            code.op(&[0x2a], 0, 1)?;
            string_method(pool, &mut code, "isEmpty", "()Z", 1)?;
            fallback.op(&[0x03], 0, 1)?;
            fallback.op(&[0xac], 1, 0)?;
            skip(&mut code, 0x99, &locals, fallback)?;
            code.op(&[0x2a], 0, 1)?;
            code.indexed(
                0xb8,
                pool.member(10, "java/lang/Integer", "parseInt", "(Ljava/lang/String;)I")?,
                1,
                1,
            )?;
            code.op(&[0xac], 1, 0)?;
        }
        "before" | "after" => {
            code.op(&[0x2a, 0x2b], 0, 2)?;
            string_method(pool, &mut code, "indexOf", "(Ljava/lang/String;)I", 2)?;
            code.op(&[0x3d], 1, 0)?; // istore_2
            locals.push(Type::Integer);
            code.op(&[0x1c], 0, 1)?;
            literal(pool, &mut fallback, "")?;
            fallback.op(&[0xb0], 1, 0)?;
            skip(&mut code, 0x9c, &locals, fallback)?; // ifge
            if name == "before" {
                code.op(&[0x2a, 0x03, 0x1c], 0, 3)?;
                string_method(pool, &mut code, "substring", "(II)Ljava/lang/String;", 3)?;
            } else {
                code.op(&[0x2a, 0x1c, 0x2b], 0, 3)?;
                string_method(pool, &mut code, "length", "()I", 1)?;
                code.op(&[0x60], 2, 1)?;
                string_method(pool, &mut code, "substring", "(I)Ljava/lang/String;", 2)?;
            }
            code.op(&[0xb0], 1, 0)?;
        }
        "substring" => {
            locals[1..].fill(Type::Integer);
            let min = pool.member(10, "java/lang/Math", "min", "(II)I")?;
            let max = pool.member(10, "java/lang/Math", "max", "(II)I")?;
            // A negative end denotes the full length. Clamp end to [0,len]
            // and start to [0,end], including reversed intervals.
            code.op(&[0x1c], 0, 1)?;
            fallback.op(&[0x2a], 0, 1)?;
            string_method(pool, &mut fallback, "length", "()I", 1)?;
            fallback.op(&[0x3d], 1, 0)?;
            skip(&mut code, 0x9c, &locals, fallback)?;
            code.op(&[0x1c, 0x2a], 0, 2)?;
            string_method(pool, &mut code, "length", "()I", 1)?;
            code.indexed(0xb8, min, 2, 1)?;
            code.op(&[0x3d], 1, 0)?;
            code.op(&[0x2a, 0x1b, 0x03], 0, 3)?;
            code.indexed(0xb8, max, 2, 1)?;
            code.op(&[0x1c], 0, 1)?;
            code.indexed(0xb8, min, 2, 1)?;
            code.op(&[0x1c], 0, 1)?;
            string_method(pool, &mut code, "substring", "(II)Ljava/lang/String;", 3)?;
            code.op(&[0xb0], 1, 0)?;
        }
        "replace" => {
            code.op(&[0x2b], 0, 1)?;
            string_method(pool, &mut code, "isEmpty", "()Z", 1)?;
            fallback.op(&[0x2a], 0, 1)?;
            fallback.op(&[0xb0], 1, 0)?;
            skip(&mut code, 0x99, &locals, fallback)?;
            code.op(&[0x2a, 0x2b, 0x2c], 0, 3)?;
            string_method(pool, &mut code, "replace", REPLACE, 3)?;
            code.op(&[0xb0], 1, 0)?;
        }
        "split" => {
            code.op(&[0x2a], 0, 1)?;
            string_method(pool, &mut code, "isEmpty", "()Z", 1)?;
            fallback.op(&[0x2a], 0, 1)?;
            fallback.indexed(
                0xb8,
                pool.member(
                    10,
                    "java/util/Collections",
                    "singletonList",
                    "(Ljava/lang/Object;)Ljava/util/List;",
                )?,
                1,
                1,
            )?;
            fallback.op(&[0xb0], 1, 0)?;
            skip(&mut code, 0x99, &locals, fallback)?;
            let tokenizer = "java/util/StringTokenizer";
            code.indexed(0xbb, pool.class(tokenizer)?, 0, 1)?;
            code.op(&[0x59, 0x2a, 0x2b], 1, 4)?;
            code.indexed(
                0xb7,
                pool.member(
                    10,
                    tokenizer,
                    "<init>",
                    "(Ljava/lang/String;Ljava/lang/String;)V",
                )?,
                3,
                0,
            )?;
            code.indexed(
                0xb8,
                pool.member(
                    10,
                    "java/util/Collections",
                    "list",
                    "(Ljava/util/Enumeration;)Ljava/util/ArrayList;",
                )?,
                1,
                1,
            )?;
            code.op(&[0xb0], 1, 0)?;
        }
        _ => unreachable!(),
    }
    let max_locals = match name {
        "length" => 2,
        "join" => 4,
        _ => locals.len() as u16,
    };
    Ok(Member {
        name: name.into(),
        descriptor: desc.into(),
        access: PRIVATE | STATIC,
        body: Some(code.body(max_locals, vec![], vec![])?),
        annotations: Default::default(),
        exceptions: vec![],
        parameters: vec![],
        signature: None,
    })
}

mod objects;
