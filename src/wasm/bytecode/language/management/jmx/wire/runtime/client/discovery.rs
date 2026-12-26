//! Resolve at connect time. A failed attempt must not pin a directory entry.
use super::*;

use directory::{NAME, TARGET};

const DELIMITER: u32 = 8;

pub(super) fn resolve<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, ENDPOINT, 0, c);
    c.extend([LocalTee(TARGET), RefIsNull, If(E)]);
    field(class, 0, 0, c);
    let string = Builtin::String;
    let starts = virtual_call(string, "startsWith", "(Ljava/lang/String;)Z", l)?;
    c.extend([
        Call(virtual_call(jmx(Jmx::ServiceUrl), "getURLPath", STR, l)?),
        LocalTee(NAME),
        Call(word("/stub/", l)),
        Call(starts),
    ]);
    reject("Serialized RMI service URL discovery unavailable", l, c);
    c.extend([
        LocalGet(NAME),
        Call(word("/jndi/", l)),
        Call(starts),
        I32Eqz,
        If(E),
    ]);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::MalformedURLException),
        [
            Call(word(
                "URL path must begin with /jndi/ or /stub/ or /ior/: ",
                l,
            )),
            LocalGet(NAME),
            Call(l.concatenate_strings(2)),
        ],
        c,
    );
    let prefix = virtual_call(string, "substring", "(I)Ljava/lang/String;", l)?;
    c.extend([
        End,
        LocalGet(NAME),
        I32Const(6),
        Call(prefix),
        LocalSet(NAME),
        LocalGet(NAME),
        I32Const(b';' as i32),
        Call(virtual_call(string, "indexOf", "(I)I", l)?),
        LocalTee(DELIMITER),
        I32Const(0),
        I32GeS,
        If(E),
        LocalGet(NAME),
        I32Const(0),
        LocalGet(DELIMITER),
        Call(virtual_call(
            string,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        LocalSet(NAME),
        End,
    ]);
    // The default JNDI RMI URL provider uses a Registry. Keep custom
    // contexts and socket factories on their own path. In particular a
    // requested TLS registry must never fall back to a plain connection.
    c.extend([LocalGet(NAME), Call(word("rmi://", l)), Call(starts)]);
    for key in [
        "java.naming.factory.initial",
        "java.naming.factory.url.pkgs",
        "com.sun.jndi.rmi.factory.socket",
    ] {
        setting(class, key, l, c)?;
        c.extend([RefIsNull, I32And]);
    }
    c.extend([
        If(E),
        LocalGet(NAME),
        Call(static_call(
            class,
            rmi::builtin(rmi::Class::Naming),
            "lookup",
            "(Ljava/lang/String;)Ljava/rmi/Remote;",
            l,
        )?),
        LocalSet(TARGET),
        Else,
    ]);
    directory::perform(class, ENV, directory::Action::Lookup, l, c)?;
    c.push(End);
    directory::check_server(TARGET, l, c);
    c.push(End);
    Ok(())
}
