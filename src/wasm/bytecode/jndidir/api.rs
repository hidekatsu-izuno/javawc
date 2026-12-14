#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Class {
    Attribute,
    Attributes,
    BasicAttribute,
    BasicAttributes,
    DirContext,
    ModificationItem,
    SearchControls,
    SearchResult,
    InitialDirContext,
    LdapDnsProvider,
    LdapDnsProviderResult,
    Cursor,
}
impl Class {
    pub(in crate::wasm::bytecode) const ALL: &[Self] = &[
        Self::Attribute,
        Self::Attributes,
        Self::BasicAttribute,
        Self::BasicAttributes,
        Self::DirContext,
        Self::ModificationItem,
        Self::SearchControls,
        Self::SearchResult,
        Self::InitialDirContext,
        Self::LdapDnsProvider,
        Self::LdapDnsProviderResult,
        Self::Cursor,
    ];
    pub(in crate::wasm::bytecode) fn name(self) -> &'static str {
        match self {
            Self::Attribute => "javax/naming/directory/Attribute",
            Self::Attributes => "javax/naming/directory/Attributes",
            Self::BasicAttribute => "javax/naming/directory/BasicAttribute",
            Self::BasicAttributes => "javax/naming/directory/BasicAttributes",
            Self::DirContext => "javax/naming/directory/DirContext",
            Self::ModificationItem => "javax/naming/directory/ModificationItem",
            Self::SearchControls => "javax/naming/directory/SearchControls",
            Self::SearchResult => "javax/naming/directory/SearchResult",
            Self::InitialDirContext => "javax/naming/directory/InitialDirContext",
            Self::LdapDnsProvider => "javax/naming/ldap/spi/LdapDnsProvider",
            Self::LdapDnsProviderResult => "javax/naming/ldap/spi/LdapDnsProviderResult",
            Self::Cursor => "javax/naming/directory/BasicAttribute$ValuesEnumImpl",
        }
    }
}
pub(super) fn entries(kind: Class) -> &'static [(&'static str, &'static str, u16)] {
    match kind {
        Class::LdapDnsProvider => &[
            ("<init>", "()V", 4),
            (
                "lookupEndpoints",
                "(Ljava/lang/String;Ljava/util/Map;)Ljava/util/Optional;",
                1025,
            ),
        ],
        Class::LdapDnsProviderResult => &[
            ("<init>", "(Ljava/lang/String;Ljava/util/List;)V", 1),
            ("getDomainName", "()Ljava/lang/String;", 1),
            ("getEndpoints", "()Ljava/util/List;", 1),
        ],
        Class::Attribute => &[
            ("getAll", "()Ljavax/naming/NamingEnumeration;", 1025),
            ("get", "()Ljava/lang/Object;", 1025),
            ("size", "()I", 1025),
            ("getID", "()Ljava/lang/String;", 1025),
            ("contains", "(Ljava/lang/Object;)Z", 1025),
            ("add", "(Ljava/lang/Object;)Z", 1025),
            ("remove", "(Ljava/lang/Object;)Z", 1025),
            ("clear", "()V", 1025),
            (
                "getAttributeSyntaxDefinition",
                "()Ljavax/naming/directory/DirContext;",
                1025,
            ),
            (
                "getAttributeDefinition",
                "()Ljavax/naming/directory/DirContext;",
                1025,
            ),
            ("clone", "()Ljava/lang/Object;", 1025),
            ("isOrdered", "()Z", 1025),
            ("get", "(I)Ljava/lang/Object;", 1025),
            ("remove", "(I)Ljava/lang/Object;", 1025),
            ("add", "(ILjava/lang/Object;)V", 1025),
            ("set", "(ILjava/lang/Object;)Ljava/lang/Object;", 1025),
        ],
        Class::Attributes => &[
            ("isCaseIgnored", "()Z", 1025),
            ("size", "()I", 1025),
            (
                "get",
                "(Ljava/lang/String;)Ljavax/naming/directory/Attribute;",
                1025,
            ),
            ("getAll", "()Ljavax/naming/NamingEnumeration;", 1025),
            ("getIDs", "()Ljavax/naming/NamingEnumeration;", 1025),
            (
                "put",
                "(Ljava/lang/String;Ljava/lang/Object;)Ljavax/naming/directory/Attribute;",
                1025,
            ),
            (
                "put",
                "(Ljavax/naming/directory/Attribute;)Ljavax/naming/directory/Attribute;",
                1025,
            ),
            (
                "remove",
                "(Ljava/lang/String;)Ljavax/naming/directory/Attribute;",
                1025,
            ),
            ("clone", "()Ljava/lang/Object;", 1025),
        ],
        Class::BasicAttribute => &[
            ("clone", "()Ljava/lang/Object;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
            ("toString", "()Ljava/lang/String;", 1),
            ("<init>", "(Ljava/lang/String;)V", 1),
            ("<init>", "(Ljava/lang/String;Ljava/lang/Object;)V", 1),
            ("<init>", "(Ljava/lang/String;Z)V", 1),
            ("<init>", "(Ljava/lang/String;Ljava/lang/Object;Z)V", 1),
            ("getAll", "()Ljavax/naming/NamingEnumeration;", 1),
            ("get", "()Ljava/lang/Object;", 1),
            ("size", "()I", 1),
            ("getID", "()Ljava/lang/String;", 1),
            ("contains", "(Ljava/lang/Object;)Z", 1),
            ("add", "(Ljava/lang/Object;)Z", 1),
            ("remove", "(Ljava/lang/Object;)Z", 1),
            ("clear", "()V", 1),
            ("isOrdered", "()Z", 1),
            ("get", "(I)Ljava/lang/Object;", 1),
            ("remove", "(I)Ljava/lang/Object;", 1),
            ("add", "(ILjava/lang/Object;)V", 1),
            ("set", "(ILjava/lang/Object;)Ljava/lang/Object;", 1),
            (
                "getAttributeSyntaxDefinition",
                "()Ljavax/naming/directory/DirContext;",
                1,
            ),
            (
                "getAttributeDefinition",
                "()Ljavax/naming/directory/DirContext;",
                1,
            ),
        ],
        Class::BasicAttributes => &[
            ("<init>", "()V", 1),
            ("<init>", "(Z)V", 1),
            ("<init>", "(Ljava/lang/String;Ljava/lang/Object;)V", 1),
            ("<init>", "(Ljava/lang/String;Ljava/lang/Object;Z)V", 1),
            ("clone", "()Ljava/lang/Object;", 1),
            ("isCaseIgnored", "()Z", 1),
            ("size", "()I", 1),
            (
                "get",
                "(Ljava/lang/String;)Ljavax/naming/directory/Attribute;",
                1,
            ),
            ("getAll", "()Ljavax/naming/NamingEnumeration;", 1),
            ("getIDs", "()Ljavax/naming/NamingEnumeration;", 1),
            (
                "put",
                "(Ljava/lang/String;Ljava/lang/Object;)Ljavax/naming/directory/Attribute;",
                1,
            ),
            (
                "put",
                "(Ljavax/naming/directory/Attribute;)Ljavax/naming/directory/Attribute;",
                1,
            ),
            (
                "remove",
                "(Ljava/lang/String;)Ljavax/naming/directory/Attribute;",
                1,
            ),
            ("toString", "()Ljava/lang/String;", 1),
            ("equals", "(Ljava/lang/Object;)Z", 1),
            ("hashCode", "()I", 1),
        ],
        Class::DirContext => &[
            (
                "getAttributes",
                "(Ljavax/naming/Name;)Ljavax/naming/directory/Attributes;",
                1025,
            ),
            (
                "getAttributes",
                "(Ljava/lang/String;)Ljavax/naming/directory/Attributes;",
                1025,
            ),
            (
                "getAttributes",
                "(Ljavax/naming/Name;[Ljava/lang/String;)Ljavax/naming/directory/Attributes;",
                1025,
            ),
            (
                "getAttributes",
                "(Ljava/lang/String;[Ljava/lang/String;)Ljavax/naming/directory/Attributes;",
                1025,
            ),
            (
                "modifyAttributes",
                "(Ljavax/naming/Name;ILjavax/naming/directory/Attributes;)V",
                1025,
            ),
            (
                "modifyAttributes",
                "(Ljava/lang/String;ILjavax/naming/directory/Attributes;)V",
                1025,
            ),
            (
                "modifyAttributes",
                "(Ljavax/naming/Name;[Ljavax/naming/directory/ModificationItem;)V",
                1025,
            ),
            (
                "modifyAttributes",
                "(Ljava/lang/String;[Ljavax/naming/directory/ModificationItem;)V",
                1025,
            ),
            (
                "bind",
                "(Ljavax/naming/Name;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1025,
            ),
            (
                "bind",
                "(Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1025,
            ),
            (
                "rebind",
                "(Ljavax/naming/Name;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1025,
            ),
            (
                "rebind",
                "(Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1025,
            ),
            (
                "createSubcontext",
                "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;)Ljavax/naming/directory/DirContext;",
                1025,
            ),
            (
                "createSubcontext",
                "(Ljava/lang/String;Ljavax/naming/directory/Attributes;)Ljavax/naming/directory/DirContext;",
                1025,
            ),
            (
                "getSchema",
                "(Ljavax/naming/Name;)Ljavax/naming/directory/DirContext;",
                1025,
            ),
            (
                "getSchema",
                "(Ljava/lang/String;)Ljavax/naming/directory/DirContext;",
                1025,
            ),
            (
                "getSchemaClassDefinition",
                "(Ljavax/naming/Name;)Ljavax/naming/directory/DirContext;",
                1025,
            ),
            (
                "getSchemaClassDefinition",
                "(Ljava/lang/String;)Ljavax/naming/directory/DirContext;",
                1025,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1025,
            ),
        ],
        Class::ModificationItem => &[
            ("<init>", "(ILjavax/naming/directory/Attribute;)V", 1),
            ("getModificationOp", "()I", 1),
            ("getAttribute", "()Ljavax/naming/directory/Attribute;", 1),
            ("toString", "()Ljava/lang/String;", 1),
        ],
        Class::SearchControls => &[
            ("<init>", "()V", 1),
            ("<init>", "(IJI[Ljava/lang/String;ZZ)V", 1),
            ("getSearchScope", "()I", 1),
            ("getTimeLimit", "()I", 1),
            ("getDerefLinkFlag", "()Z", 1),
            ("getReturningObjFlag", "()Z", 1),
            ("getCountLimit", "()J", 1),
            ("getReturningAttributes", "()[Ljava/lang/String;", 1),
            ("setSearchScope", "(I)V", 1),
            ("setTimeLimit", "(I)V", 1),
            ("setDerefLinkFlag", "(Z)V", 1),
            ("setReturningObjFlag", "(Z)V", 1),
            ("setCountLimit", "(J)V", 1),
            ("setReturningAttributes", "([Ljava/lang/String;)V", 1),
        ],
        Class::SearchResult => &[
            (
                "<init>",
                "(Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "<init>",
                "(Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;Z)V",
                1,
            ),
            (
                "<init>",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "<init>",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;Z)V",
                1,
            ),
            ("getAttributes", "()Ljavax/naming/directory/Attributes;", 1),
            ("setAttributes", "(Ljavax/naming/directory/Attributes;)V", 1),
            ("toString", "()Ljava/lang/String;", 1),
        ],
        Class::InitialDirContext => &[
            ("<init>", "(Z)V", 4),
            ("<init>", "()V", 1),
            ("<init>", "(Ljava/util/Hashtable;)V", 1),
            (
                "getAttributes",
                "(Ljava/lang/String;)Ljavax/naming/directory/Attributes;",
                1,
            ),
            (
                "getAttributes",
                "(Ljava/lang/String;[Ljava/lang/String;)Ljavax/naming/directory/Attributes;",
                1,
            ),
            (
                "getAttributes",
                "(Ljavax/naming/Name;)Ljavax/naming/directory/Attributes;",
                1,
            ),
            (
                "getAttributes",
                "(Ljavax/naming/Name;[Ljava/lang/String;)Ljavax/naming/directory/Attributes;",
                1,
            ),
            (
                "modifyAttributes",
                "(Ljava/lang/String;ILjavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "modifyAttributes",
                "(Ljavax/naming/Name;ILjavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "modifyAttributes",
                "(Ljava/lang/String;[Ljavax/naming/directory/ModificationItem;)V",
                1,
            ),
            (
                "modifyAttributes",
                "(Ljavax/naming/Name;[Ljavax/naming/directory/ModificationItem;)V",
                1,
            ),
            (
                "bind",
                "(Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "bind",
                "(Ljavax/naming/Name;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "rebind",
                "(Ljava/lang/String;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "rebind",
                "(Ljavax/naming/Name;Ljava/lang/Object;Ljavax/naming/directory/Attributes;)V",
                1,
            ),
            (
                "createSubcontext",
                "(Ljava/lang/String;Ljavax/naming/directory/Attributes;)Ljavax/naming/directory/DirContext;",
                1,
            ),
            (
                "createSubcontext",
                "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;)Ljavax/naming/directory/DirContext;",
                1,
            ),
            (
                "getSchema",
                "(Ljava/lang/String;)Ljavax/naming/directory/DirContext;",
                1,
            ),
            (
                "getSchema",
                "(Ljavax/naming/Name;)Ljavax/naming/directory/DirContext;",
                1,
            ),
            (
                "getSchemaClassDefinition",
                "(Ljava/lang/String;)Ljavax/naming/directory/DirContext;",
                1,
            ),
            (
                "getSchemaClassDefinition",
                "(Ljavax/naming/Name;)Ljavax/naming/directory/DirContext;",
                1,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
            (
                "search",
                "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
            (
                "search",
                "(Ljavax/naming/Name;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
                1,
            ),
        ],
        Class::Cursor => &[
            ("hasMore", "()Z", 1),
            ("hasMoreElements", "()Z", 1),
            ("next", "()Ljava/lang/Object;", 1),
            ("nextElement", "()Ljava/lang/Object;", 1),
            ("close", "()V", 1),
        ],
    }
}
pub(in crate::wasm::bytecode) fn method_exceptions(
    owner: &str,
    name: &str,
    _desc: &str,
) -> &'static [&'static str] {
    match (owner, name) {
        // Every directory operation and all InitialDirContext constructors
        // declare NamingException, including both Name and String overloads.
        ("javax/naming/ldap/spi/LdapDnsProvider", "lookupEndpoints")
        | ("javax/naming/directory/DirContext" | "javax/naming/directory/InitialDirContext", _)
        | (
            "javax/naming/directory/Attribute" | "javax/naming/directory/BasicAttribute",
            "get" | "getAll" | "getAttributeDefinition" | "getAttributeSyntaxDefinition",
        ) => &["javax/naming/NamingException"],
        _ => &[],
    }
}
pub(in crate::wasm::bytecode) fn signature(
    owner: &str,
    name: &str,
    desc: &str,
) -> Option<&'static str> {
    if let Some(owner) = owner.strip_prefix("javax/naming/ldap/spi/") {
        return match (owner, name, desc) {
            (
                "LdapDnsProvider",
                "lookupEndpoints",
                "(Ljava/lang/String;Ljava/util/Map;)Ljava/util/Optional;",
            ) => Some(
                "(Ljava/lang/String;Ljava/util/Map<**>;)Ljava/util/Optional<Ljavax/naming/ldap/spi/LdapDnsProviderResult;>;",
            ),
            ("LdapDnsProviderResult", "<init>", "(Ljava/lang/String;Ljava/util/List;)V") => {
                Some("(Ljava/lang/String;Ljava/util/List<Ljava/lang/String;>;)V")
            }
            ("LdapDnsProviderResult", "getEndpoints", "()Ljava/util/List;") => {
                Some("()Ljava/util/List<Ljava/lang/String;>;")
            }
            _ => None,
        };
    }
    match (owner.strip_prefix("javax/naming/directory/")?, name, desc) {
        ("InitialDirContext", "<init>", "(Ljava/util/Hashtable;)V") => {
            Some("(Ljava/util/Hashtable<**>;)V")
        }
        ("Attribute" | "BasicAttribute", "getAll", "()Ljavax/naming/NamingEnumeration;") => {
            Some("()Ljavax/naming/NamingEnumeration<*>;")
        }
        ("Attributes", "getAll", "()Ljavax/naming/NamingEnumeration;") => {
            Some("()Ljavax/naming/NamingEnumeration<+Ljavax/naming/directory/Attribute;>;")
        }
        ("BasicAttributes", "getAll", "()Ljavax/naming/NamingEnumeration;") => {
            Some("()Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/Attribute;>;")
        }
        ("Attributes" | "BasicAttributes", "getIDs", "()Ljavax/naming/NamingEnumeration;") => {
            Some("()Ljavax/naming/NamingEnumeration<Ljava/lang/String;>;")
        }
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljava/lang/String;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljava/lang/String;Ljavax/naming/directory/Attributes;[Ljava/lang/String;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljavax/naming/Name;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljava/lang/String;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljava/lang/String;Ljavax/naming/directory/Attributes;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljavax/naming/Name;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljavax/naming/Name;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljava/lang/String;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljava/lang/String;Ljava/lang/String;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljavax/naming/Name;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljavax/naming/Name;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        (
            "DirContext" | "InitialDirContext",
            "search",
            "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration;",
        ) => Some(
            "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;Ljavax/naming/directory/SearchControls;)Ljavax/naming/NamingEnumeration<Ljavax/naming/directory/SearchResult;>;",
        ),
        _ => None,
    }
}
