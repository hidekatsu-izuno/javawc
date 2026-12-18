//! LDAP controls and delegation to application-supplied JNDI contexts.
use super::super::{
    collections, documents::nonnull, instant::static_call, naming::Class as Naming, standard,
};
use super::*;
use crate::wasm::archive_runtime::{Import, ldap_control::*};
use wasm_encoder::{HeapType, RefType};
const TLS: &str = "1.3.6.1.4.1.1466.20037";
const CONTROL: &str = "[Ljavax/naming/ldap/Control;";
pub(super) fn api(owner: Class) -> &'static [Entry] {
    match owner {
        ControlFactory => &[
            ("<init>", "()V", 4, &[]),
            (
                "getControlInstance",
                "(Ljavax/naming/ldap/Control;)Ljavax/naming/ldap/Control;",
                1025,
                &["javax/naming/NamingException"],
            ),
            (
                "getControlInstance",
                "(Ljavax/naming/ldap/Control;Ljavax/naming/Context;Ljava/util/Hashtable;)Ljavax/naming/ldap/Control;",
                9,
                &["javax/naming/NamingException"],
            ),
        ],
        ExtendedRequest => &[
            ("getID", "()Ljava/lang/String;", 1025, &[]),
            ("getEncodedValue", "()[B", 1025, &[]),
            (
                "createExtendedResponse",
                "(Ljava/lang/String;[BII)Ljavax/naming/ldap/ExtendedResponse;",
                1025,
                &["javax/naming/NamingException"],
            ),
        ],
        ExtendedResponse => &[
            ("getID", "()Ljava/lang/String;", 1025, &[]),
            ("getEncodedValue", "()[B", 1025, &[]),
        ],
        HasControls => &[(
            "getControls",
            "()[Ljavax/naming/ldap/Control;",
            1025,
            &["javax/naming/NamingException"],
        )],
        InitialLdapContext => &[
            ("<init>", "()V", 1, &["javax/naming/NamingException"]),
            (
                "<init>",
                "(Ljava/util/Hashtable;[Ljavax/naming/ldap/Control;)V",
                1,
                &["javax/naming/NamingException"],
            ),
            (
                "extendedOperation",
                "(Ljavax/naming/ldap/ExtendedRequest;)Ljavax/naming/ldap/ExtendedResponse;",
                1,
                &["javax/naming/NamingException"],
            ),
            (
                "newInstance",
                "([Ljavax/naming/ldap/Control;)Ljavax/naming/ldap/LdapContext;",
                1,
                &["javax/naming/NamingException"],
            ),
            (
                "reconnect",
                "([Ljavax/naming/ldap/Control;)V",
                1,
                &["javax/naming/NamingException"],
            ),
            (
                "getConnectControls",
                "()[Ljavax/naming/ldap/Control;",
                1,
                &["javax/naming/NamingException"],
            ),
            (
                "setRequestControls",
                "([Ljavax/naming/ldap/Control;)V",
                1,
                &["javax/naming/NamingException"],
            ),
            (
                "getRequestControls",
                "()[Ljavax/naming/ldap/Control;",
                1,
                &["javax/naming/NamingException"],
            ),
            (
                "getResponseControls",
                "()[Ljavax/naming/ldap/Control;",
                1,
                &["javax/naming/NamingException"],
            ),
        ],
        LdapContext => &[
            (
                "extendedOperation",
                "(Ljavax/naming/ldap/ExtendedRequest;)Ljavax/naming/ldap/ExtendedResponse;",
                1025,
                &["javax/naming/NamingException"],
            ),
            (
                "newInstance",
                "([Ljavax/naming/ldap/Control;)Ljavax/naming/ldap/LdapContext;",
                1025,
                &["javax/naming/NamingException"],
            ),
            (
                "reconnect",
                "([Ljavax/naming/ldap/Control;)V",
                1025,
                &["javax/naming/NamingException"],
            ),
            (
                "getConnectControls",
                "()[Ljavax/naming/ldap/Control;",
                1025,
                &["javax/naming/NamingException"],
            ),
            (
                "setRequestControls",
                "([Ljavax/naming/ldap/Control;)V",
                1025,
                &["javax/naming/NamingException"],
            ),
            (
                "getRequestControls",
                "()[Ljavax/naming/ldap/Control;",
                1025,
                &["javax/naming/NamingException"],
            ),
            (
                "getResponseControls",
                "()[Ljavax/naming/ldap/Control;",
                1025,
                &["javax/naming/NamingException"],
            ),
        ],
        PagedResultsControl => &[
            ("<init>", "(IZ)V", 1, &["java/io/IOException"]),
            ("<init>", "(I[BZ)V", 1, &["java/io/IOException"]),
        ],
        PagedResultsResponseControl => &[
            (
                "<init>",
                "(Ljava/lang/String;Z[B)V",
                1,
                &["java/io/IOException"],
            ),
            ("getResultSize", "()I", 1, &[]),
            ("getCookie", "()[B", 1, &[]),
        ],
        SortControl => &[
            (
                "<init>",
                "(Ljava/lang/String;Z)V",
                1,
                &["java/io/IOException"],
            ),
            (
                "<init>",
                "([Ljava/lang/String;Z)V",
                1,
                &["java/io/IOException"],
            ),
            (
                "<init>",
                "([Ljavax/naming/ldap/SortKey;Z)V",
                1,
                &["java/io/IOException"],
            ),
        ],
        SortKey => &[
            ("<init>", "(Ljava/lang/String;)V", 1, &[]),
            ("<init>", "(Ljava/lang/String;ZLjava/lang/String;)V", 1, &[]),
            ("getAttributeID", "()Ljava/lang/String;", 1, &[]),
            ("isAscending", "()Z", 1, &[]),
            ("getMatchingRuleID", "()Ljava/lang/String;", 1, &[]),
        ],
        SortResponseControl => &[
            (
                "<init>",
                "(Ljava/lang/String;Z[B)V",
                1,
                &["java/io/IOException"],
            ),
            ("isSorted", "()Z", 1, &[]),
            ("getResultCode", "()I", 1, &[]),
            ("getAttributeID", "()Ljava/lang/String;", 1, &[]),
            ("getException", "()Ljavax/naming/NamingException;", 1, &[]),
        ],
        StartTlsRequest => &[
            ("<init>", "()V", 1, &[]),
            ("getID", "()Ljava/lang/String;", 1, &[]),
            ("getEncodedValue", "()[B", 1, &[]),
            (
                "createExtendedResponse",
                "(Ljava/lang/String;[BII)Ljavax/naming/ldap/ExtendedResponse;",
                1,
                &["javax/naming/NamingException"],
            ),
        ],
        StartTlsResponse => &[
            ("<init>", "()V", 4, &[]),
            ("getID", "()Ljava/lang/String;", 1, &[]),
            ("getEncodedValue", "()[B", 1, &[]),
            (
                "setEnabledCipherSuites",
                "([Ljava/lang/String;)V",
                1025,
                &[],
            ),
            (
                "setHostnameVerifier",
                "(Ljavax/net/ssl/HostnameVerifier;)V",
                1025,
                &[],
            ),
            (
                "negotiate",
                "()Ljavax/net/ssl/SSLSession;",
                1025,
                &["java/io/IOException"],
            ),
            (
                "negotiate",
                "(Ljavax/net/ssl/SSLSocketFactory;)Ljavax/net/ssl/SSLSession;",
                1025,
                &["java/io/IOException"],
            ),
            ("close", "()V", 1025, &["java/io/IOException"]),
        ],
        UnsolicitedNotification => &[
            ("getReferrals", "()[Ljava/lang/String;", 1025, &[]),
            (
                "getException",
                "()Ljavax/naming/NamingException;",
                1025,
                &[],
            ),
        ],
        UnsolicitedNotificationEvent => &[
            (
                "<init>",
                "(Ljava/lang/Object;Ljavax/naming/ldap/UnsolicitedNotification;)V",
                1,
                &[],
            ),
            (
                "getNotification",
                "()Ljavax/naming/ldap/UnsolicitedNotification;",
                1,
                &[],
            ),
            (
                "dispatch",
                "(Ljavax/naming/ldap/UnsolicitedNotificationListener;)V",
                1,
                &[],
            ),
        ],
        UnsolicitedNotificationListener => &[(
            "notificationReceived",
            "(Ljavax/naming/ldap/UnsolicitedNotificationEvent;)V",
            1025,
            &[],
        )],
        DirectoryManager => &[
            (
                "getContinuationDirContext",
                "(Ljavax/naming/CannotProceedException;)Ljavax/naming/directory/DirContext;",
                9,
                &["javax/naming/NamingException"],
            ),
            (
                "getObjectInstance",
                "(Ljava/lang/Object;Ljavax/naming/Name;Ljavax/naming/Context;Ljava/util/Hashtable;Ljavax/naming/directory/Attributes;)Ljava/lang/Object;",
                9,
                &["java/lang/Exception"],
            ),
            (
                "getStateToBind",
                "(Ljava/lang/Object;Ljavax/naming/Name;Ljavax/naming/Context;Ljava/util/Hashtable;Ljavax/naming/directory/Attributes;)Ljavax/naming/spi/DirStateFactory$Result;",
                9,
                &["javax/naming/NamingException"],
            ),
        ],
        _ => unreachable!(),
    }
}

pub(super) fn emit<R: Read + Seek>(
    owner: Class,
    name: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let put = |index| W::StructSet {
        struct_type_index: class,
        field_index: index,
    };
    let assign = |index, v| [W::LocalGet(0), cast(class), v, put(index)];
    match (owner, name) {
        (SortKey, "<init>") => {
            c.extend(assign(0, W::LocalGet(1)));
            if d.contains('Z') {
                c.extend(assign(1, W::LocalGet(2)));
                c.extend(assign(2, W::LocalGet(3)));
            } else {
                c.extend(assign(1, W::I32Const(1)));
            }
        }
        (SortKey, _) => field(
            class,
            match name {
                "getAttributeID" => 0,
                "isAscending" => 1,
                _ => 2,
            },
            0,
            c,
        ),
        (PagedResultsControl | SortControl, "<init>") => {
            let cookie = d.contains("[B");
            let oid = if owner == SortControl {
                "1.2.840.113556.1.4.473"
            } else {
                "1.2.840.113556.1.4.319"
            };
            c.extend(assign(0, W::Call(word(oid, l))));
            c.extend(assign(1, W::LocalGet(if cookie { 3 } else { 2 })));
            if owner == SortControl {
                return sort(class, d, l, c);
            }
            let local = if cookie { 4 } else { 3 };
            begin(PAGE, W::LocalGet(1), c);
            empty("[C", l, c)?;
            if cookie {
                nullable_array(2, false, l, c)?;
            } else {
                empty("[B", l, c)?;
            }
            finish(local, l, c);
            c.extend(assign(2, W::LocalGet(local + 1)));
            return Ok(vec![ValType::I32, PAYLOAD]);
        }
        (PagedResultsResponseControl | SortResponseControl, "<init>") => {
            for i in 0..3 {
                c.extend(assign(i, W::LocalGet(i + 1)));
            }
            nonnull(3, l, c);
            let paged = owner == PagedResultsResponseControl;
            begin(
                if paged { PAGE_RESPONSE } else { SORT_RESPONSE },
                W::I32Const(0),
                c,
            );
            empty("[C", l, c)?;
            c.extend([W::LocalGet(3), cast(l.classes.load("[B")?)]);
            finish(4, l, c);
            c.extend(assign(3, W::LocalGet(4)));
            if paged {
                c.extend([
                    W::LocalGet(5),
                    cast(l.classes.load("[B")?),
                    W::ArrayLen,
                    W::If(E),
                ]);
                c.extend(assign(4, W::LocalGet(5)));
            } else {
                let chars = l.classes.load("[C")?;
                c.extend([
                    W::LocalGet(5),
                    W::RefTestNonNull(HeapType::Concrete(chars)),
                    W::If(E),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(5),
                    cast(chars),
                    W::StructNew(l.runtime_string()),
                    put(4),
                ]);
            }
            c.push(W::End);
            return Ok(vec![ValType::I32, PAYLOAD]);
        }
        (PagedResultsResponseControl | SortResponseControl, "getResultCode" | "getResultSize") => {
            field(class, 3, 0, c)
        }
        (PagedResultsResponseControl | SortResponseControl, "getCookie" | "getAttributeID") => {
            field(class, 4, 0, c)
        }
        (SortResponseControl, "isSorted") => {
            field(class, 3, 0, c);
            c.push(W::I32Eqz);
        }
        (SortResponseControl, "getException") => {
            field(class, 3, 0, c);
            c.extend([W::LocalTee(1), W::I32Eqz, W::If(E), NIL, W::Return, W::End]);
            use Naming::*;
            for (n, error, detail) in [
                (1, NamingException, "Operations Error"),
                (2, CommunicationException, "Protocol Error"),
                (3, TimeLimitExceededException, "Timelimit Exceeded"),
                (4, SizeLimitExceededException, "Sizelimit Exceeded"),
                (5, NamingException, "Compare False"),
                (6, NamingException, "Compare True"),
                (
                    7,
                    AuthenticationNotSupportedException,
                    "Authentication Method Not Supported",
                ),
                (
                    8,
                    AuthenticationNotSupportedException,
                    "Strong Authentication Required",
                ),
                (10, NamingException, "Referral"),
                (11, LimitExceededException, "Administrative Limit Exceeded"),
                (
                    12,
                    OperationNotSupportedException,
                    "Unavailable Critical Extension",
                ),
                (
                    13,
                    AuthenticationNotSupportedException,
                    "Confidentiality Required",
                ),
                (14, AuthenticationException, "SASL Bind In Progress"),
                (16, NoSuchAttributeException, "No Such Attribute"),
                (
                    17,
                    InvalidAttributeIdentifierException,
                    "Undefined Attribute Type",
                ),
                (18, InvalidSearchFilterException, "Inappropriate Matching"),
                (19, InvalidAttributeValueException, "Constraint Violation"),
                (20, AttributeInUseException, "Attribute Or Value Exists"),
                (
                    21,
                    InvalidAttributeValueException,
                    "Invalid Attribute Syntax",
                ),
                (32, NameNotFoundException, "No Such Object"),
                (33, NamingException, "Alias Problem"),
                (34, InvalidNameException, "Invalid DN Syntax"),
                (36, NamingException, "Alias Dereferencing Problem"),
                (
                    48,
                    AuthenticationNotSupportedException,
                    "Inappropriate Authentication",
                ),
                (49, AuthenticationException, "Invalid Credentials"),
                (50, NoPermissionException, "Insufficient Access Rights"),
                (51, ServiceUnavailableException, "Busy"),
                (52, ServiceUnavailableException, "Unavailable"),
                (53, OperationNotSupportedException, "Unwilling To Perform"),
                (54, NamingException, "Loop Detect"),
                (64, InvalidNameException, "Naming Violation"),
                (65, SchemaViolationException, "Object Class Violation"),
                (66, ContextNotEmptyException, "Not Allowed On Non-leaf"),
                (67, SchemaViolationException, "Not Allowed On RDN"),
                (68, NameAlreadyBoundException, "Entry Already Exists"),
                (
                    69,
                    SchemaViolationException,
                    "Object Class Modifications Prohibited",
                ),
                (71, NamingException, "Affects Multiple DSAs"),
                (80, NamingException, "Other"),
            ] {
                let (ty, init) = collections::constructor(
                    class,
                    Builtin::Naming(error),
                    "(Ljava/lang/String;)V",
                    l,
                )?;
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(n),
                    W::I32Eq,
                    W::If(E),
                    W::StructNewDefault(ty),
                    W::LocalTee(2),
                    W::Call(word(&format!("[LDAP: error code {n} - {detail}]"), l)),
                    W::Call(init),
                    W::LocalGet(2),
                    W::Return,
                    W::End,
                ]);
            }
            // OpenJDK omits the closing bracket for reserved table entries.
            let (ty, init) = collections::constructor(
                class,
                Builtin::Naming(NamingException),
                "(Ljava/lang/String;)V",
                l,
            )?;
            let concat = call(
                Builtin::String,
                "concat",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?;
            c.extend([
                W::StructNewDefault(ty),
                W::LocalTee(2),
                W::Call(word("[LDAP: error code ", l)),
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    l,
                )?),
                W::Call(concat),
                W::LocalGet(1),
                W::I32Const(90),
                W::I32GtU,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word("]", l)),
                W::Else,
                W::Call(word("", l)),
                W::End,
                W::Call(concat),
                W::Call(init),
                W::LocalGet(2),
            ]);
            return Ok(vec![ValType::I32, PAYLOAD]);
        }
        (StartTlsResponse | StartTlsRequest, "<init>") => {}
        (StartTlsResponse | StartTlsRequest, "getID") => c.push(W::Call(word(TLS, l))),
        (StartTlsResponse | StartTlsRequest, "getEncodedValue") => c.push(NIL),
        (StartTlsRequest, "createExtendedResponse") => {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(1),
                W::Call(word(TLS, l)),
                W::Call(l.string_equals()),
                W::I32Eqz,
                W::If(E),
            ]);
            throw(Builtin::Naming(Naming::ConfigurationException), l, c);
            c.extend([W::End, W::End]);
            let loader = Builtin::by_name("java/util/ServiceLoader").unwrap();
            let id = l.classes.load_builtin(B(StartTlsResponse));
            c.extend([
                W::Call(l.class_mirror(id).1),
                W::Call(static_call(
                    class,
                    loader,
                    "load",
                    "(Ljava/lang/Class;)Ljava/util/ServiceLoader;",
                    l,
                )?),
                W::Call(call(loader, "iterator", "()Ljava/util/Iterator;", l)?),
                W::LocalTee(1),
                W::Call(call(
                    Builtin::Collections(collections::Class::Iterator),
                    "hasNext",
                    "()Z",
                    l,
                )?),
                W::If(E),
                W::LocalGet(1),
                W::Call(call(
                    Builtin::Collections(collections::Class::Iterator),
                    "next",
                    "()Ljava/lang/Object;",
                    l,
                )?),
                W::Return,
                W::End,
            ]);
            throw(
                Builtin::Naming(Naming::OperationNotSupportedException),
                l,
                c,
            );
        }
        (UnsolicitedNotificationEvent, "<init>") => {
            let (_, ctor) =
                collections::constructor(class, owner.parent(), "(Ljava/lang/Object;)V", l)?;
            c.extend([W::LocalGet(0), W::LocalGet(1), W::Call(ctor)]);
            c.extend(assign(1, W::LocalGet(2)));
        }
        (UnsolicitedNotificationEvent, "getNotification") => field(class, 1, 0, c),
        (UnsolicitedNotificationEvent, "dispatch") => c.extend([
            W::LocalGet(1),
            W::LocalGet(0),
            W::Call(call(
                B(UnsolicitedNotificationListener),
                "notificationReceived",
                "(Ljavax/naming/ldap/UnsolicitedNotificationEvent;)V",
                l,
            )?),
        ]),
        (InitialLdapContext, "<init>") => return init_context(class, d, l, c),
        (InitialLdapContext, _) => {
            let local = if d.starts_with("()") { 1 } else { 2 };
            c.extend([
                W::LocalGet(0),
                W::Call(default_context(l)?),
                W::LocalTee(local),
            ]);
            let iface = l.classes.load_builtin(B(LdapContext));
            l.type_test(iface, c);
            c.extend([W::I32Eqz, W::If(E)]);
            throw(Builtin::Naming(Naming::NotContextException), l, c);
            c.extend([W::End, W::LocalGet(local)]);
            if local == 2 {
                c.push(W::LocalGet(1));
            }
            c.push(W::Call(call(B(LdapContext), name, d, l)?));
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn init_context<R: Read + Seek>(
    class: u32,
    d: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let init = context_call("init", "(Ljava/util/Hashtable;)V", l)?;
    if d == "()V" {
        c.extend([W::LocalGet(0), NIL, W::Call(init)]);
        return Ok(vec![]);
    }
    let table = Builtin::by_name("java/util/Hashtable").unwrap();
    let (ty, ctor) = collections::constructor(class, table, "()V", l)?;
    let ctl = l.classes.load(CONTROL)?;
    let put = call(
        table,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    c.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(E),
        W::StructNewDefault(ty),
        W::LocalTee(1),
        W::Call(ctor),
        W::Else,
        W::LocalGet(1),
        W::Call(call(table, "clone", "()Ljava/lang/Object;", l)?),
        W::LocalSet(1),
        W::End,
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::LocalGet(2),
        cast(ctl),
        W::ArrayLen,
        W::ArrayNewDefault(ctl),
        W::LocalTee(3),
        cast(ctl),
        W::I32Const(0),
        W::LocalGet(2),
        cast(ctl),
        W::I32Const(0),
        W::LocalGet(2),
        cast(ctl),
        W::ArrayLen,
        W::ArrayCopy {
            array_type_index_dst: ctl,
            array_type_index_src: ctl,
        },
        W::LocalGet(1),
        W::Call(word("java.naming.ldap.control.connect", l)),
        W::LocalGet(3),
        W::Call(put),
        W::Drop,
        W::End,
        W::LocalGet(1),
        W::Call(word("java.naming.ldap.version", l)),
        W::Call(word("3", l)),
        W::Call(put),
        W::Drop,
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(init),
    ]);
    Ok(vec![PAYLOAD])
}

fn begin(op: i32, index: W<'static>, c: &mut Vec<W<'static>>) {
    let none = || W::RefNull(RefType::EXTERNREF.heap_type);
    c.extend([none(), none(), W::I32Const(op), index]);
}

fn empty<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([W::I32Const(0), W::ArrayNewDefault(l.classes.load(name)?)]);
    Ok(())
}

fn nullable_array<R: Read + Seek>(
    local: u32,
    text: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(local),
        W::RefIsNull,
        // A null Java value becomes an empty byte array. Both branches
        // supply the non-null array required by the JndiLdap import.
        W::If(BlockType::Result(ValType::Ref(RefType {
            nullable: false,
            ..RefType::ARRAYREF
        }))),
    ]);
    empty("[B", l, c)?;
    c.extend([W::Else, W::LocalGet(local)]);
    if text {
        c.extend(standard::backing(l.runtime_string(), l.classes.load("[C")?));
    } else {
        c.push(cast(l.classes.load("[B")?));
    }
    c.push(W::End);
    Ok(())
}

fn finish<R: Read + Seek>(local: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let bytes = l.classes.load("[B").expect("byte array");
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::Call(l.import(Import::JndiLdap)),
        W::LocalSet(local + 1),
        W::LocalSet(local),
        W::RefIsNull,
        W::If(E),
    ]);
    throw(Builtin::IOException, l, c);
    c.push(W::End);
}

fn sort<R: Read + Seek>(
    class: u32,
    d: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let stream = Builtin::by_name("java/io/ByteArrayOutputStream").unwrap();
    let (ty, init) = collections::constructor(class, stream, "()V", l)?;
    c.extend([W::StructNewDefault(ty), W::LocalTee(3), W::Call(init)]);
    let keys = d.contains("SortKey;");
    let array = if d.starts_with("([") {
        Some(l.classes.load(if keys {
            "[Ljavax/naming/ldap/SortKey;"
        } else {
            "[Ljava/lang/String;"
        })?)
    } else {
        None
    };
    if let Some(a) = array {
        nonnull(1, l, c);
        c.extend([
            W::Block(E),
            W::Loop(E),
            W::LocalGet(4),
            W::LocalGet(1),
            cast(a),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(1),
            cast(a),
            W::LocalGet(4),
            W::ArrayGet(a),
            W::LocalSet(5),
        ]);
    } else {
        c.extend([W::LocalGet(1), W::LocalSet(5)]);
    }
    if keys {
        nonnull(5, l, c);
        c.extend([
            W::LocalGet(5),
            W::Call(call(
                B(SortKey),
                "getMatchingRuleID",
                "()Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(6),
            W::LocalGet(5),
            W::Call(call(B(SortKey), "isAscending", "()Z", l)?),
            W::LocalSet(7),
            W::LocalGet(5),
            W::Call(call(
                B(SortKey),
                "getAttributeID",
                "()Ljava/lang/String;",
                l,
            )?),
            W::LocalSet(5),
        ]);
    }
    // A null attribute ID is encoded as an empty BER octet string.
    // The SortKey object itself and the input array must still be non-null.
    c.extend([
        W::LocalGet(5),
        W::RefIsNull,
        W::If(E),
        W::Call(word("", l)),
        W::LocalSet(5),
        W::End,
    ]);
    begin(
        SORT_KEY,
        if keys { W::LocalGet(7) } else { W::I32Const(1) },
        c,
    );
    c.push(W::LocalGet(5));
    c.extend(standard::backing(l.runtime_string(), l.classes.load("[C")?));
    nullable_array(6, true, l, c)?;
    finish(7, l, c);
    c.extend([
        W::LocalGet(3),
        W::LocalGet(8),
        W::Call(call(stream, "write", "([B)V", l)?),
    ]);
    if array.is_some() {
        c.extend([
            W::LocalGet(4),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(4),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    begin(SORT, W::I32Const(0), c);
    empty("[C", l, c)?;
    c.extend([
        W::LocalGet(3),
        W::Call(call(stream, "toByteArray", "()[B", l)?),
        cast(l.classes.load("[B")?),
    ]);
    finish(7, l, c);
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(8),
        W::StructSet {
            struct_type_index: class,
            field_index: 2,
        },
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}
