//! Java callbacks own their arrays. A clear operation overwrites stored
//! password units with spaces but does not change the password's length.
use super::*;
const INVALID: Builtin = Builtin::IllegalArgumentException;
const STRINGS: &str = "[Ljava/lang/String;";

fn require_text<R: Read + Seek>(
    local: u32,
    msg: Option<&str>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(INT)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(local),
        literal("", l),
        W::Call(l.string_equals()),
        W::End,
    ]);
    fail_if(INVALID, msg, l, c)
}

fn options<R: Read + Seek>(
    source: u32,
    default: u32,
    base: u32,
    choice: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load(STRINGS)?;
    let msg = Some(if choice {
        "Missing/invalid prompt/choices"
    } else {
        "Invalid options and/or default option"
    });
    c.extend([W::LocalGet(source), W::RefIsNull]);
    fail_if(INVALID, msg, l, c);
    c.extend([
        W::LocalGet(default),
        W::LocalGet(source),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
    ]);
    fail_if(INVALID, msg, l, c);
    crypto::clone_array(a, source, base, base + 1, false, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(base + 1),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(base),
        cast(a),
        W::LocalGet(base + 1),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(base + 1),
        W::ArrayGet(a),
        W::LocalSet(base + 2),
    ]);
    require_text(
        base + 2,
        Some(if choice {
            "Null/empty choices value"
        } else {
            "Invalid option value"
        }),
        l,
        c,
    );
    c.extend([W::Br(0), W::End, W::End]);
    Ok(vec![PAYLOAD, INT, PAYLOAD])
}
fn clear<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let chars = l.classes.load("[C")?;
    field(class, 2, 0, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, 2, 0, c);
    c.extend([cast(chars), W::I32Const(0), W::I32Const(32)]);
    field(class, 2, 0, c);
    c.extend([cast(chars), W::ArrayLen, W::ArrayFill(chars), W::End]);
    Ok(())
}
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    let Method { owner, name, desc } = m;
    match (owner, name) {
        (CallerPrincipalCallback, "<init>") => {
            set(class, 0, 1, c);
            set(class, if desc.contains("Principal;") { 1 } else { 2 }, 2, c);
        }
        (GroupPrincipalCallback | PasswordValidationCallback, "<init>") => {
            set(class, 0, 1, c);
            set(class, 1, 2, c);
            if owner == PasswordValidationCallback {
                // Jakarta Authentication clones the input only. The getter exposes
                // the same array that clearPassword overwrites.
                crypto::clone_array(l.classes.load("[C")?, 3, 4, 5, true, c);
                set(class, 2, 4, c);
                locals = vec![PAYLOAD, INT];
            }
        }
        (_, "getSubject") => field(class, 0, 0, c),
        (_, "getPrincipal" | "getGroups" | "getUsername") => field(class, 1, 0, c),
        (CallerPrincipalCallback, "getName") | (PasswordValidationCallback, "getPassword") => {
            field(class, 2, 0, c)
        }
        (PasswordValidationCallback, "getResult") => field(class, 3, 0, c),
        (PasswordValidationCallback, "setResult") => set(class, 3, 1, c),
        (UnsupportedCallbackException, "<init>") => {
            set(class, exceptions::THROWABLE_FIELDS.len() as u32, 1, c);
            if desc.contains("String;") {
                set(class, exceptions::DETAIL_FIELD, 2, c)
            }
        }
        (UnsupportedCallbackException, "getCallback") => {
            field(class, exceptions::THROWABLE_FIELDS.len() as u32, 0, c)
        }
        (SaslException | AuthenticationException, "<init>") => {
            if desc != "()V" {
                set(class, exceptions::DETAIL_FIELD, 1, c)
            }
            if desc.contains("Throwable;") {
                c.extend([
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                set(class, exceptions::CAUSE_FIELD, 2, c);
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(exceptions::CAUSE_LOCKED),
                    store(class, 3),
                    W::End,
                ]);
            }
        }
        (SaslException, "getCause") => field(class, exceptions::CAUSE_FIELD, 0, c),
        (SaslException, "initCause" | "toString") => {
            let method = MethodRef {
                class: Builtin::Throwable.name().into(),
                name: name.into(),
                descriptor: desc.into(),
            };
            let target = l.special_call(class, &method, false)?.0;
            c.push(W::LocalGet(0));
            if name == "initCause" {
                c.extend([W::LocalGet(1), W::Call(target)])
            } else {
                c.extend([W::Call(target), W::LocalSet(1)]);
                field(class, exceptions::CAUSE_FIELD, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::LocalGet(1),
                    literal(" [Caused by ", l),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    literal("]", l),
                    W::Call(l.concatenate_strings(4)),
                    W::End,
                ]);
                locals = vec![PAYLOAD; 2]
            }
        }
        (LanguageCallback, "<init>") => {}
        (NameCallback | TextInputCallback | RealmCallback, "<init>") => {
            require_text(1, None, l, c);
            set(class, 0, 1, c);
            if desc.matches(';').count() == 2 {
                require_text(2, None, l, c);
                set(class, 1, 2, c)
            }
        }
        (PasswordCallback, "<init>") => {
            require_text(1, None, l, c);
            set(class, 0, 1, c);
            set(class, 1, 2, c)
        }
        (AuthorizeCallback, "<init>") => {
            set(class, 0, 1, c);
            set(class, 1, 2, c)
        }
        (ChoiceCallback | RealmChoiceCallback, "<init>") => {
            require_text(1, Some("Missing/invalid prompt/choices"), l, c);
            locals = options(2, 3, 5, true, l, c)?;
            for (i, v) in [1, 5, 3, 4].into_iter().enumerate() {
                set(class, i as u32, v, c)
            }
        }
        (TextOutputCallback, "<init>") => {
            c.extend([W::LocalGet(1), W::I32Const(2), W::I32GtU]);
            fail_if(INVALID, None, l, c);
            require_text(2, None, l, c);
            set(class, 0, 1, c);
            set(class, 1, 2, c)
        }
        (ConfirmationCallback, "<init>") => {
            let msg = if desc.starts_with("(L") { 2 } else { 1 };
            let opt = msg + 1;
            let def = msg + 2;
            c.extend([W::LocalGet(msg), W::I32Const(2), W::I32GtU]);
            fail_if(INVALID, Some("Invalid msgType"), l, c);
            if msg == 2 {
                require_text(1, Some("Invalid prompt"), l, c);
                set(class, 0, 1, c)
            }
            set(class, 1, msg, c);
            set(class, 4, def, c);
            if desc.contains('[') {
                locals = options(opt, def, def + 1, false, l, c)?;
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(-1),
                    store(class, 2),
                ]);
                set(class, 3, def + 1, c);
            } else {
                c.extend([W::LocalGet(opt), W::I32Const(2), W::I32GtU]);
                fail_if(INVALID, Some("Invalid optionType"), l, c);
                c.extend([
                    W::LocalGet(def),
                    W::LocalGet(opt),
                    W::I32Const(1),
                    W::I32Add,
                    W::I32GtU,
                    W::LocalGet(opt),
                    W::I32Const(2),
                    W::I32Eq,
                    W::LocalGet(def),
                    W::I32Const(2),
                    W::I32LtS,
                    W::I32And,
                    W::I32Or,
                ]);
                fail_if(INVALID, Some("Invalid default option"), l, c);
                set(class, 2, opt, c)
            }
        }
        (_, "getPrompt" | "getLocale" | "getAuthenticationID")
        | (TextOutputCallback, "getMessageType") => field(class, 0, 0, c),
        (
            _,
            "getDefaultName" | "getDefaultText" | "getMessage" | "isEchoOn" | "getAuthorizationID"
            | "getMessageType",
        ) => field(class, 1, 0, c),
        (_, "getName" | "getText" | "getDefaultChoice" | "getOptionType" | "isAuthorized") => {
            field(class, 2, 0, c)
        }
        (_, "allowMultipleSelections") => field(class, 3, 0, c),
        (_, "getDefaultOption") => field(class, 4, 0, c),
        (_, "getSelectedIndex") => field(class, 5, 0, c),
        (_, "getAuthorizedID") => {
            field(class, 2, 0, c);
            c.push(W::If(BlockType::Result(PAYLOAD)));
            field(class, 3, 0, c);
            c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
            field(class, 1, 0, c);
            c.push(W::Else);
            field(class, 3, 0, c);
            c.extend([W::End, W::Else, NIL, W::End])
        }
        (_, "setLocale") => set(class, 0, 1, c),
        (_, "setName" | "setText" | "setAuthorized") => set(class, 2, 1, c),
        (_, "setAuthorizedID") => set(class, 3, 1, c),
        (ConfirmationCallback, "setSelectedIndex") => set(class, 5, 1, c),
        (ChoiceCallback, "setSelectedIndex") => c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[I")?,
                array_size: 1,
            },
            store(class, 4),
        ]),
        (_, "setSelectedIndexes" | "setPassword") => {
            let (a, i) = if name == "setPassword" {
                clear(class, l, c)?;
                ("[C", 2)
            } else {
                field(class, 3, 0, c);
                c.push(W::I32Eqz);
                fail_if(Builtin::UnsupportedOperationException, None, l, c);
                ("[I", 4)
            };
            crypto::clone_array(l.classes.load(a)?, 1, 2, 3, true, c);
            set(class, i, 2, c);
            locals = vec![PAYLOAD, INT]
        }
        (_, "clearPassword") => clear(class, l, c)?,
        (_, "getPassword" | "getOptions" | "getChoices" | "getSelectedIndexes") => {
            let (i, a) = match name {
                "getPassword" => (2, "[C"),
                "getChoices" => (1, STRINGS),
                "getOptions" => (3, STRINGS),
                _ => (4, "[I"),
            };
            field(class, i, 0, c);
            c.push(W::LocalSet(1));
            crypto::clone_array(l.classes.load(a)?, 1, 2, 3, true, c);
            c.push(W::LocalGet(2));
            locals = vec![PAYLOAD, PAYLOAD, INT]
        }
        _ => unreachable!("SASL callback method {name}"),
    }
    Ok(locals)
}
