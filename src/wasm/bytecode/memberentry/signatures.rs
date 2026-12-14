use super::*;
const PARSE: &str = "(Ljava/lang/String;)Ljava/lang/classfile/Signature;";
pub(super) fn parse<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        Builtin::MemberEntry(Signature),
        "parseFrom",
        PARSE,
        l,
    )?))
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let sig = Builtin::MemberEntry(Signature);
    let char_at = call(STRING, "charAt", "(I)C", l)?;
    let len = call(STRING, "length", "()I", l)?;
    match m.name {
        "parseFrom" => {
            nonnull(0, l, c);
            c.extend([
                W::LocalGet(0),
                len.clone(),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            throw(BAD, l, c);
            c.extend([
                W::End,
                W::LocalGet(0),
                W::I32Const(0),
                char_at,
                W::LocalSet(1),
            ]);
            for (lead, kind) in [
                ('L', ParsedClassTypeSig),
                ('T', ParsedTypeVarSig),
                ('[', ParsedArrayTypeSig),
            ] {
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(lead as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    len.clone(),
                    W::I32Const(if lead == '[' { 2 } else { 3 }),
                    W::I32LtU,
                    W::If(BlockType::Empty),
                ]);
                throw(BAD, l, c);
                if lead != '[' {
                    c.extend([
                        W::End,
                        W::LocalGet(0),
                        W::LocalGet(0),
                        len.clone(),
                        W::I32Const(1),
                        W::I32Sub,
                        call(STRING, "charAt", "(I)C", l)?,
                        W::I32Const(59),
                        W::I32Ne,
                        W::If(BlockType::Empty),
                    ]);
                    throw(BAD, l, c)
                }
                c.push(W::End);
                if lead == '[' {
                    // Check dimensions in a loop and parse the element exactly once.
                    c.extend([
                        W::Block(BlockType::Empty),
                        W::Loop(BlockType::Empty),
                        W::LocalGet(2),
                        W::I32Const(1),
                        W::I32Add,
                        W::LocalTee(2),
                        W::I32Const(255),
                        W::I32GtU,
                        W::LocalGet(2),
                        W::LocalGet(0),
                        len.clone(),
                        W::I32GeU,
                        W::I32Or,
                        W::If(BlockType::Empty),
                    ]);
                    throw(BAD, l, c);
                    c.extend([
                        W::End,
                        W::LocalGet(0),
                        W::LocalGet(2),
                        call(STRING, "charAt", "(I)C", l)?,
                        W::I32Const(91),
                        W::I32Eq,
                        W::BrIf(0),
                        W::End,
                        W::End,
                        W::LocalGet(0),
                        W::LocalGet(2),
                        call(STRING, "substring", "(I)Ljava/lang/String;", l)?,
                        parse(class, l)?,
                        W::Drop,
                    ]);
                } else if lead == 'T' {
                    c.extend([
                        W::LocalGet(0),
                        W::I32Const(59),
                        call(STRING, "indexOf", "(I)I", l)?,
                        W::LocalGet(0),
                        len.clone(),
                        W::I32Const(1),
                        W::I32Sub,
                        W::I32Ne,
                        W::If(BlockType::Empty),
                    ]);
                    throw(BAD, l, c);
                    c.push(W::End);
                }
                c.extend([W::LocalGet(0), W::StructNew(kind.ty(l)), W::Return, W::End])
            }
            c.extend([
                W::LocalGet(0),
                len,
                W::I32Const(1),
                W::I32Ne,
                W::Call(concat::word("BCDFIJSZV", l)),
                W::LocalGet(1),
                call(STRING, "indexOf", "(I)I", l)?,
                W::I32Const(0),
                W::I32LtS,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
            throw(BAD, l, c);
            c.extend([
                W::End,
                W::LocalGet(0),
                W::StructNew(ParsedBaseTypeSig.ty(l)),
            ]);
            return Ok(vec![INT, INT]);
        }
        "signatureString" | "toString" => field(class, 0, 0, c),
        "baseType" => {
            field(class, 0, 0, c);
            c.extend([W::I32Const(0), char_at])
        }
        "componentSignature" => {
            field(class, 0, 0, c);
            c.extend([
                W::I32Const(1),
                call(STRING, "substring", "(I)Ljava/lang/String;", l)?,
                parse(class, l)?,
            ])
        }
        "identifier" => {
            field(class, 0, 0, c);
            c.push(W::I32Const(1));
            field(class, 0, 0, c);
            c.extend([
                len,
                W::I32Const(1),
                W::I32Sub,
                call(STRING, "substring", "(II)Ljava/lang/String;", l)?,
            ])
        }
        "of" if m.owner == ClassTypeSig => return super::arguments::factory(m, class, l, c),
        "of" if m.owner == TypeVarSig => {
            nonnull(0, l, c);
            c.extend([
                W::Call(concat::word("T", l)),
                W::LocalGet(0),
                W::Call(concat::word(";", l)),
                W::Call(l.concatenate_strings(3)),
                parse(class, l)?,
            ])
        }
        "of" if m.owner == ArrayTypeSig => {
            let count = m.desc.starts_with("(I");
            let source = u32::from(count);
            nonnull(source, l, c);
            if count {
                c.extend([
                    W::LocalGet(0),
                    W::I32Const(1),
                    W::I32Sub,
                    W::I32Const(255),
                    W::I32GeU,
                    W::If(BlockType::Empty),
                ]);
                throw(BAD, l, c);
                c.push(W::End)
            }
            c.push(W::Call(concat::word("[", l)));
            if count {
                c.extend([
                    W::LocalGet(0),
                    call(STRING, "repeat", "(I)Ljava/lang/String;", l)?,
                ])
            }
            c.extend([
                W::LocalGet(source),
                call(sig, "signatureString", TEXT, l)?,
                W::Call(l.concatenate_strings(2)),
                parse(class, l)?,
            ])
        }
        "of" => {
            if m.desc.starts_with("(C") {
                c.extend([
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        STRING,
                        "valueOf",
                        "(C)Ljava/lang/String;",
                        l,
                    )?),
                ])
            } else {
                nonnull(0, l, c);
                if m.owner == BaseTypeSig {
                    c.extend([
                        W::LocalGet(0),
                        call(CLASS, "isPrimitive", "()Z", l)?,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    throw(BAD, l, c);
                    c.push(W::End)
                }
                c.extend([W::LocalGet(0), call(CLASS, "descriptorString", TEXT, l)?])
            }
            c.push(parse(class, l)?)
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
