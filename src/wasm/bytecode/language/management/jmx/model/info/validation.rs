use super::*;
const COPY: u32 = 2;
const VALUE: u32 = 3;
fn fail<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalSet(VALUE),
        NULL,
        NULL,
        W::LocalGet(VALUE),
        W::I32Const(0),
        NULL,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        NULL,
        W::Call(word("Invalid Descriptor argument", l)),
        false,
    ));
    c.extend([
        W::StructNew(l.exception(jmx(Jmx::RuntimeOperationsException))),
        W::Throw(exceptions::TAG),
    ]);
}
pub(super) fn set<R: Read + Seek>(
    k: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bean = k == ModelMBeanInfoSupport;
    let kind = match k {
        ModelMBeanInfoSupport => "mbean",
        ModelMBeanAttributeInfo => "attribute",
        ModelMBeanNotificationInfo => "notification",
        _ => "operation",
    };
    let get = virtual_call(
        DESC,
        "getFieldValue",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        l,
    )?;
    let put = virtual_call(
        DESC,
        "setField",
        "(Ljava/lang/String;Ljava/lang/Object;)V",
        l,
    )?;
    let eq = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    let text = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    let (ty, init) = collections::constructor(class, builtin(DescriptorSupport), "()V", l)?;
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(COPY),
        W::Call(init),
        W::LocalGet(COPY),
        W::Call(word("name", l)),
    ]);
    field(class, 0, 0, c);
    c.extend([
        W::Call(put),
        W::LocalGet(COPY),
        W::Call(word("descriptorType", l)),
        W::Call(word(kind, l)),
        W::Call(put),
        W::Else,
        W::LocalGet(1),
        W::Call(virtual_call(DESC, "clone", CLONE, l)?),
        W::LocalSet(COPY),
        W::End,
    ]);
    let extra: &[(&str, &str)] = match k {
        ModelMBeanOperationInfo => &[("role", "operation")],
        ModelMBeanConstructorInfo => &[("role", "constructor")],
        ModelMBeanNotificationInfo => &[("severity", "6")],
        ModelMBeanInfoSupport => &[
            ("persistPolicy", "never"),
            ("log", "F"),
            ("visibility", "1"),
        ],
        _ => &[],
    };
    for (key, value) in std::iter::once(("displayName", "")).chain(extra.iter().copied()) {
        let key = word(key, l);
        c.extend([
            W::LocalGet(COPY),
            W::Call(key),
            W::Call(get),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(COPY),
            W::Call(key),
        ]);
        if value.is_empty() {
            field(class, 0, 0, c);
        } else {
            c.push(W::Call(word(value, l)));
        }
        c.extend([W::Call(put), W::End]);
    }
    c.extend([W::LocalGet(COPY),W::Call(virtual_call(DESC,"isValid","()Z",l)?),W::I32Eqz,W::If(BlockType::Empty),W::Call(word("The isValid() method of the Descriptor object itself returned false,one or more required fields are invalid. Descriptor:",l)),W::LocalGet(COPY),W::Call(text),W::Call(l.concatenate_strings(2))]);
    fail(l, c);
    c.push(W::End);
    for key in ["name", "descriptorType", "role", "targetType"] {
        if bean && key == "name"
            || key == "role" && kind != "operation"
            || key == "targetType" && k != ModelMBeanOperationInfo
        {
            continue;
        }
        c.extend([
            W::LocalGet(COPY),
            W::Call(word(key, l)),
            W::Call(get),
            W::LocalSet(VALUE),
        ]);
        let string = l.classes.load_builtin(Builtin::String);
        if key == "targetType" {
            c.extend([
                W::LocalGet(VALUE),
                W::RefIsNull,
                W::I32Eqz,
                W::LocalGet(VALUE),
            ]);
            l.type_test(string, c);
            c.extend([W::I32Eqz,W::I32And,W::If(BlockType::Empty),W::Call(word("The Descriptor field \"targetValue\" is invalid class.  Expected: java.lang.String,  was: ",l)),W::LocalGet(VALUE),W::Call(virtual_call(Builtin::Object,"getClass","()Ljava/lang/Class;",l)?),W::Call(virtual_call(Builtin::Class,"getName",TEXT,l)?),W::Call(l.concatenate_strings(2))]);
            fail(l, c);
            c.push(W::End);
            continue;
        }
        c.push(W::LocalGet(VALUE));
        l.type_test(string, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::ClassCastException),
        ));
        c.push(W::End);
        let allowed: &[&str] = match key {
            "name" => &[""],
            "descriptorType" => &[kind],
            "role" if k == ModelMBeanConstructorInfo => &["constructor"],
            _ => &["operation", "setter", "getter"],
        };
        for (i, v) in allowed.iter().enumerate() {
            if key == "name" {
                field(class, 0, 0, c);
            } else {
                c.push(W::Call(word(v, l)));
            }
            c.extend([W::LocalGet(VALUE), W::Call(eq)]);
            if i != 0 {
                c.push(W::I32Or);
            }
        }
        c.extend([W::I32Eqz,W::If(BlockType::Empty),W::Call(word(&format!("The Descriptor \"{key}\" field does not match the object described.  Expected: "),l))]);
        if key == "name" {
            field(class, 0, 0, c);
        } else if bean {
            c.push(W::Call(word(kind, l)));
        } else if allowed.len() == 1 {
            c.push(W::Call(word(&format!("\"{}\"", allowed[0]), l)));
        } else {
            c.push(W::Call(word("\"operation\", \"setter\", or \"getter\"", l)));
        }
        c.extend([
            W::Call(word(" , was: ", l)),
            W::LocalGet(VALUE),
            W::Call(l.concatenate_strings(4)),
        ]);
        fail(l, c);
        c.push(W::End);
    }
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(COPY),
        W::StructSet {
            struct_type_index: class,
            field_index: if bean { 6 } else { 2 },
        },
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
