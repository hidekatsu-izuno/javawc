use super::*;
const PROPERTIES: [&str; 4] = [
    "javax.xml.catalog.files",
    "javax.xml.catalog.prefer",
    "javax.xml.catalog.defer",
    "javax.xml.catalog.resolve",
];
const DEFAULTS: [&str; 4] = ["", "public", "true", "strict"];
const ACTIONS: [&str; 3] = ["continue", "ignore", "strict"];

fn default_value<R: Read + Seek>(i: usize, l: &mut Linker<R>) -> W<'static> {
    if i == 0 {
        W::RefNull(NULL_REF)
    } else {
        W::Call(word(DEFAULTS[i], l))
    }
}
pub(super) fn emit<R: Read + Seek>(
    op: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let enumeration = l.classes.load_builtin(Builtin::Enum);
    match op {
        Method::New(builder) => {
            // PREFER is a builder-only setting. The other properties may be
            // supplied with -D, with the builder taking precedence.
            let get = static_call(
                class,
                Builtin::System,
                "getProperty",
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?;
            for (i, property) in PROPERTIES.iter().enumerate() {
                if i == 1 {
                    c.push(default_value(i, l));
                    continue;
                }
                c.extend([
                    W::Call(word(property, l)),
                    default_value(i, l),
                    W::Call(get),
                ]);
            }
            c.push(W::StructNew(instance(
                if builder { Builder } else { Features },
                l,
            )));
        }
        Method::Build => {
            for i in 0..4 {
                field(class, i, 0, c);
            }
            c.push(W::StructNew(instance(Features, l)));
        }
        Method::ActionType => {
            let ty = instance(Action, l);
            c.push(W::Call(l.initialize(ty)));
            for (&name, value) in Action.constants().iter().zip(ACTIONS) {
                c.extend([
                    W::Call(word(value, l)),
                    W::LocalGet(0),
                    W::Call(l.string_equals()),
                    W::If(BlockType::Empty),
                    W::GlobalGet(l.object_constant(Builtin::Catalog(Action), name).index),
                    W::Return,
                    W::End,
                ]);
            }
            throw(INVALID, l, c);
        }
        _ => {
            let arg = u32::from(matches!(op, Method::Get | Method::With));
            nonnull(arg, l, c);
            if matches!(op, Method::With) {
                nonnull(2, l, c);
            }
            let count = if matches!(op, Method::ActionText) {
                3
            } else {
                4
            };
            for i in 0..count {
                field(enumeration, 1, arg, c);
                c.extend([W::I32Const(i as i32), W::I32Eq, W::If(BlockType::Empty)]);
                match op {
                    Method::ActionText => c.push(W::Call(word(ACTIONS[i], l))),
                    Method::FeatureText(true) => c.push(W::Call(word(PROPERTIES[i], l))),
                    Method::FeatureText(false) => c.push(default_value(i, l)),
                    Method::Get => field(class, i as u32, 0, c),
                    Method::With => {
                        if i == 0 {
                            // URI syntax is checked before any file is opened.
                            c.extend([
                                W::LocalGet(2),
                                W::Call(word(";", l)),
                                W::Call(virtual_call(
                                    Builtin::String,
                                    "split",
                                    "(Ljava/lang/String;)[Ljava/lang/String;",
                                    l,
                                )?),
                                W::Call(static_call(
                                    class,
                                    Builtin::Catalog(Manager),
                                    "validateFiles",
                                    "([Ljava/lang/String;)V",
                                    l,
                                )?),
                            ]);
                        } else {
                            let choices: &[&str] = match i {
                                1 => &["public", "system"],
                                2 => &["true", "false"],
                                _ => &ACTIONS,
                            };
                            for (n, &choice) in choices.iter().enumerate() {
                                c.extend([
                                    W::LocalGet(2),
                                    W::Call(word(choice, l)),
                                    W::Call(l.string_equals()),
                                ]);
                                if n > 0 {
                                    c.push(W::I32Or);
                                }
                            }
                            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                            throw(INVALID, l, c);
                            c.push(W::End);
                        }
                        store(class, 0, i as u32, W::LocalGet(2), c);
                        c.push(W::LocalGet(0));
                    }
                    _ => unreachable!(),
                }
                c.extend([W::Return, W::End]);
            }
            c.push(W::Unreachable);
        }
    }
    Ok(())
}
