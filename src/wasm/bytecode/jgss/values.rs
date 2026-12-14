use super::*;
const MAJOR: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
const MAJOR_TEXT: &[&str] = &[
    "Channel binding mismatch",
    "Unsupported mechanism requested",
    "Invalid name provided",
    "Name of unsupported type provided",
    "Invalid input status selector",
    "Token had invalid integrity check",
    "Specified security context expired",
    "Expired credentials detected",
    "Defective credential detected",
    "Defective token detected",
    "Failure unspecified at GSS-API level",
    "Security context init/accept not yet called or context deleted",
    "No valid credentials provided",
    "Unsupported QOP value",
    "Operation unauthorized",
    "Operation unavailable",
    "Duplicate credential element requested",
    "Name contains multi-mechanism elements",
    "The token was a duplicate of an earlier token",
    "The token's validity period has expired",
    "A later token has already been processed",
    "An expected per-message token was not received",
];
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match m.owner {
        Prop => match m.name {
            "<init>" => {
                if m.desc == "(Z)V" {
                    set(class, 1, 1, c)
                } else {
                    set(class, 0, 1, c);
                    set(class, 1, 2, c)
                }
            }
            "setQOP" => set(class, 0, 1, c),
            "setPrivacy" => set(class, 1, 1, c),
            "setSupplementaryStates" => {
                for i in 1..=6 {
                    set(class, i + 1, i, c)
                }
            }
            name => {
                let index = [
                    "getQOP",
                    "getPrivacy",
                    "isDuplicateToken",
                    "isOldToken",
                    "isUnseqToken",
                    "isGapToken",
                    "getMinorStatus",
                    "getMinorString",
                ]
                .iter()
                .position(|&n| n == name)
                .unwrap();
                field(class, index as u32, 0, c);
            }
        },
        Error => match m.name {
            "<init>" => {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::I32Const(11),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Sub,
                    W::I32Const(MAJOR_TEXT.len() as i32),
                    W::I32LtU,
                    W::Select,
                    store(class, MAJOR),
                ]);
                if m.desc != "(I)V" {
                    set(class, MAJOR + 1, 2, c);
                    set(class, MAJOR + 2, 3, c);
                }
            }
            "getMajor" => field(class, MAJOR, 0, c),
            "getMinor" => field(class, MAJOR + 1, 0, c),
            "getMinorString" => field(class, MAJOR + 2, 0, c),
            "setMinor" => {
                set(class, MAJOR + 1, 1, c);
                set(class, MAJOR + 2, 2, c);
            }
            "getMajorString" => {
                field(class, MAJOR + 3, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                for (i, text) in MAJOR_TEXT.iter().enumerate() {
                    field(class, MAJOR, 0, c);
                    c.extend([
                        W::I32Const(i as i32 + 1),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        literal(text, l),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend([literal(MAJOR_TEXT[10], l), W::Else]);
                field(class, MAJOR + 3, 0, c);
                c.push(W::End);
            }
            "getMessage" => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Jgss(Error),
                        "getMajorString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                ]);
                field(class, MAJOR + 1, 0, c);
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    literal(" (Mechanism level: ", l),
                ]);
                field(class, MAJOR + 2, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    literal("null", l),
                    W::Else,
                ]);
                field(class, MAJOR + 2, 0, c);
                c.extend([
                    W::End,
                    literal(")", l),
                    W::Call(l.concatenate_strings(3)),
                    W::Else,
                    literal("", l),
                    W::End,
                    W::Call(l.concatenate_strings(2)),
                ]);
            }
            "toString" => c.extend([
                literal("GSSException: ", l),
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::Jgss(Error),
                    "getMessage",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::Call(l.concatenate_strings(2)),
            ]),
            _ => unreachable!(),
        },
        Binding => match m.name {
            "<init>" | "getApplicationData" => {
                let init = m.name == "<init>";
                let src = if !init {
                    field(class, 2, 0, c);
                    c.push(W::LocalSet(1));
                    1
                } else if m.desc == "([B)V" {
                    1
                } else {
                    set(class, 0, 1, c);
                    set(class, 1, 2, c);
                    3
                };
                crypto::clone_array(l.classes.load("[B")?, src, src + 1, src + 2, true, c);
                if init {
                    set(class, 2, src + 1, c);
                    return Ok(vec![PAYLOAD, INT]);
                }
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, INT]);
            }
            "getInitiatorAddress" => field(class, 0, 0, c),
            "getAcceptorAddress" => field(class, 1, 0, c),
            "equals" => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(INT)),
                ]);
                for index in 0..3 {
                    field(class, index, 0, c);
                    field(class, index, 1, c);
                    let (owner, desc) = if index == 2 {
                        (ARRAYS, "([B[B)Z")
                    } else {
                        (Builtin::Objects, "(Ljava/lang/Object;Ljava/lang/Object;)Z")
                    };
                    c.push(W::Call(static_call(class, owner, "equals", desc, l)?));
                    if index > 0 {
                        c.push(W::I32And)
                    }
                }
                c.extend([W::Else, W::I32Const(0), W::End]);
            }
            "hashCode" => {
                for i in 0..3 {
                    field(class, i, 0, c);
                    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    field(class, i, 0, c);
                    let hash = if i == 2 {
                        static_call(class, ARRAYS, "hashCode", "([B)I", l)?
                    } else {
                        virtual_call(Builtin::Object, "hashCode", "()I", l)?
                    };
                    c.extend([W::Call(hash), W::Return, W::End]);
                }
                c.push(W::I32Const(1));
            }
            _ => unreachable!(),
        },
        _ => unreachable!(),
    }
    Ok(vec![])
}
