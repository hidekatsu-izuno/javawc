//! Resolve known pageContext getters at translation time. Saved references
//! use the same descriptors after checking the receiver's Servlet interface.
use super::{
    CONTEXT, Code, Helpers, Pool, REQ, RES, Scope, Value, interface,
    scopes::{self, SESSION},
};
use anyhow::{Result, bail};

const COOKIE_CONFIG: &str = "jakarta/servlet/SessionCookieConfig";
const JSP_CONFIG: &str = "jakarta/servlet/descriptor/JspConfigDescriptor";
const CONNECTION: &str = "jakarta/servlet/ServletConnection";
const MAPPING: &str = "jakarta/servlet/http/HttpServletMapping";
const PRINCIPAL: &str = "java/security/Principal";
const OUT: &str = "jakarta/servlet/jsp/JspWriter";
const PAGE: &str = "jakarta/servlet/Servlet";
const CONFIG: &str = "jakarta/servlet/ServletConfig";
const TEXT: &str = "Ljava/lang/String;";
const NAMES: &str = "Ljava/util/Enumeration;";
const APPLICATION: &str = "Ljakarta/servlet/ServletContext;";

pub(crate) struct Getter {
    owner: &'static str,
    key: &'static str,
    name: &'static str,
    ty: &'static str,
}

macro_rules! getters {
    ($($owner:ident => {$($key:ident: $name:ident => $ty:expr,)*})*) => {
        &[$($(Getter{owner:$owner,key:stringify!($key),name:stringify!($name),ty:$ty},)*)*]
    }
}
const GETTERS: &[Getter] = getters! {
    OUT => {
        bufferSize: getBufferSize => "I",
        autoFlush: isAutoFlush => "Z",
        remaining: getRemaining => "I",
    }
    PAGE => {
        servletInfo: getServletInfo => TEXT,
        servletConfig: getServletConfig => "Ljakarta/servlet/ServletConfig;",
    }
    REQ => {
        method: getMethod => TEXT,
        requestId: getRequestId => TEXT,
        protocolRequestId: getProtocolRequestId => TEXT,
        servletConnection: getServletConnection => "Ljakarta/servlet/ServletConnection;",
        httpServletMapping: getHttpServletMapping => "Ljakarta/servlet/http/HttpServletMapping;",
        userPrincipal: getUserPrincipal => "Ljava/security/Principal;",
        trailerFieldsReady: isTrailerFieldsReady => "Z",
        trailerFields: getTrailerFields => "Ljava/util/Map;",
        contextPath: getContextPath => TEXT,
        requestURI: getRequestURI => TEXT,
        requestURL: getRequestURL => "Ljava/lang/StringBuffer;",
        servletPath: getServletPath => TEXT,
        pathInfo: getPathInfo => TEXT,
        pathTranslated: getPathTranslated => TEXT,
        inputStream: getInputStream => "Ljakarta/servlet/ServletInputStream;",
        reader: getReader => "Ljava/io/BufferedReader;",
        parts: getParts => "Ljava/util/Collection;",
        asyncContext: getAsyncContext => "Ljakarta/servlet/AsyncContext;",
        queryString: getQueryString => TEXT,
        characterEncoding: getCharacterEncoding => TEXT,
        contentType: getContentType => TEXT,
        contentLength: getContentLength => "I",
        contentLengthLong: getContentLengthLong => "J",
        scheme: getScheme => TEXT,
        protocol: getProtocol => TEXT,
        secure: isSecure => "Z",
        serverName: getServerName => TEXT,
        serverPort: getServerPort => "I",
        remoteAddr: getRemoteAddr => TEXT,
        remoteHost: getRemoteHost => TEXT,
        remotePort: getRemotePort => "I",
        localAddr: getLocalAddr => TEXT,
        localName: getLocalName => TEXT,
        localPort: getLocalPort => "I",
        remoteUser: getRemoteUser => TEXT,
        authType: getAuthType => TEXT,
        requestedSessionId: getRequestedSessionId => TEXT,
        requestedSessionIdValid: isRequestedSessionIdValid => "Z",
        requestedSessionIdFromCookie: isRequestedSessionIdFromCookie => "Z",
        requestedSessionIdFromURL: isRequestedSessionIdFromURL => "Z",
        asyncSupported: isAsyncSupported => "Z",
        asyncStarted: isAsyncStarted => "Z",
        dispatcherType: getDispatcherType => "Ljakarta/servlet/DispatcherType;",
        locale: getLocale => "Ljava/util/Locale;",
        locales: getLocales => NAMES,
        headerNames: getHeaderNames => NAMES,
        attributeNames: getAttributeNames => NAMES,
        parameterNames: getParameterNames => NAMES,
        parameterMap: getParameterMap => "Ljava/util/Map;",
        cookies: getCookies => "[Ljakarta/servlet/http/Cookie;",
        session: getSession => "Ljakarta/servlet/http/HttpSession;",
        servletContext: getServletContext => APPLICATION,
    }
    CONNECTION => {
        connectionId: getConnectionId => TEXT,
        protocol: getProtocol => TEXT,
        protocolConnectionId: getProtocolConnectionId => TEXT,
        secure: isSecure => "Z",
    }
    MAPPING => {
        matchValue: getMatchValue => TEXT,
        pattern: getPattern => TEXT,
        servletName: getServletName => TEXT,
        mappingMatch: getMappingMatch => "Ljakarta/servlet/http/MappingMatch;",
    }
    PRINCIPAL => {
        name: getName => TEXT,
    }
    RES => {
        status: getStatus => "I",
        trailerFields: getTrailerFields => "Ljava/util/function/Supplier;",
        outputStream: getOutputStream => "Ljakarta/servlet/ServletOutputStream;",
        writer: getWriter => "Ljava/io/PrintWriter;",
        committed: isCommitted => "Z",
        contentType: getContentType => TEXT,
        characterEncoding: getCharacterEncoding => TEXT,
        bufferSize: getBufferSize => "I",
        locale: getLocale => "Ljava/util/Locale;",
        headerNames: getHeaderNames => "Ljava/util/Collection;",
    }
    SESSION => {
        id: getId => TEXT,
        creationTime: getCreationTime => "J",
        lastAccessedTime: getLastAccessedTime => "J",
        maxInactiveInterval: getMaxInactiveInterval => "I",
        new: isNew => "Z",
        attributeNames: getAttributeNames => NAMES,
        servletContext: getServletContext => APPLICATION,
    }
    CONFIG => {
        servletName: getServletName => TEXT,
        initParameterNames: getInitParameterNames => NAMES,
        servletContext: getServletContext => APPLICATION,
    }
    COOKIE_CONFIG => {
        name: getName => TEXT,
        domain: getDomain => TEXT,
        path: getPath => TEXT,
        comment: getComment => TEXT,
        httpOnly: isHttpOnly => "Z",
        secure: isSecure => "Z",
        maxAge: getMaxAge => "I",
        attributes: getAttributes => "Ljava/util/Map;",
    }
    JSP_CONFIG => {
        taglibs: getTaglibs => "Ljava/util/Collection;",
        jspPropertyGroups: getJspPropertyGroups => "Ljava/util/Collection;",
    }
    CONTEXT => {
        sessionCookieConfig: getSessionCookieConfig => "Ljakarta/servlet/SessionCookieConfig;",
        jspConfigDescriptor: getJspConfigDescriptor => "Ljakarta/servlet/descriptor/JspConfigDescriptor;",
        defaultSessionTrackingModes: getDefaultSessionTrackingModes => "Ljava/util/Set;",
        effectiveSessionTrackingModes: getEffectiveSessionTrackingModes => "Ljava/util/Set;",
        servletRegistrations: getServletRegistrations => "Ljava/util/Map;",
        filterRegistrations: getFilterRegistrations => "Ljava/util/Map;",
        classLoader: getClassLoader => "Ljava/lang/ClassLoader;",
        contextPath: getContextPath => TEXT,
        servletContextName: getServletContextName => TEXT,
        virtualServerName: getVirtualServerName => TEXT,
        majorVersion: getMajorVersion => "I",
        minorVersion: getMinorVersion => "I",
        effectiveMajorVersion: getEffectiveMajorVersion => "I",
        effectiveMinorVersion: getEffectiveMinorVersion => "I",
        sessionTimeout: getSessionTimeout => "I",
        requestCharacterEncoding: getRequestCharacterEncoding => TEXT,
        responseCharacterEncoding: getResponseCharacterEncoding => TEXT,
        initParameterNames: getInitParameterNames => NAMES,
        attributeNames: getAttributeNames => NAMES,
    }
};

impl Value {
    pub(crate) fn servlet_property(base: &str, key: &str) -> Result<Option<Self>> {
        let Some(owner) = base.strip_prefix("pageContext.").and_then(page_owner) else {
            return Ok(None);
        };
        let Some(getter) = GETTERS.iter().find(|g| g.owner == owner && g.key == key) else {
            if owner == PAGE {
                return Ok(None);
            }
            bail!("unsupported EL expression {base}.{key}")
        };
        Ok(Some(Self::ServletProperty(getter)))
    }
}

fn page_owner(name: &str) -> Option<&'static str> {
    Some(match name {
        "page" => PAGE,
        "out" => OUT,
        "request" => REQ,
        "response" => RES,
        "session" => SESSION,
        "servletConfig" => CONFIG,
        "servletContext" => CONTEXT,
        _ => return None,
    })
}

// Restrict a computed name to the public contract of the receiver. A key
// supplied by the client must not pull in same-named application getters.
#[derive(Default)]
pub(super) struct Aliases {
    variables: scopes::Bindings<&'static str>,
}

impl Aliases {
    // Assignments can be conditional. Keep the possible interfaces and test
    // the actual receiver in readProperty, including after a rebinding.
    pub(super) fn remember(&mut self, key: Option<&str>, scope: Option<Scope>, value: &Value) {
        for owner in self.receivers(value) {
            self.variables.insert(key, scope, owner);
        }
    }

    fn saved(&self, id: Option<&str>, scope: Option<Scope>) -> Vec<&'static str> {
        self.variables.candidates(id, scope).collect()
    }

    pub(super) fn receivers(&self, base: &Value) -> Vec<&'static str> {
        match base {
            Value::ScopedMember(root, name) if matches!(root.as_ref(), Value::PageContext) => {
                return page_owner(name).into_iter().collect();
            }
            Value::ServletProperty(getter) => return getter.receiver_type().into_iter().collect(),
            Value::Lookup(id) => return self.saved(Some(id), None),
            Value::Member(id, name) => return self.results(self.saved(Some(id), None), name),
            Value::ScopedMember(root, name) => return self.results(self.receivers(root), name),
            Value::Index(root, key) => {
                let owners = self.receivers(root);
                if owners.is_empty() {
                    return Vec::new();
                }
                let mut keys = Vec::new();
                let fixed = super::property::property_names(key, &mut keys);
                GETTERS
                    .iter()
                    .filter(|g| owners.contains(&g.owner) && (!fixed || keys.contains(&g.key)))
                    .filter_map(Getter::receiver_type)
                    .collect()
            }
            Value::Select(_, yes, no) => {
                let mut types = self.receivers(yes);
                types.extend(self.receivers(no));
                return types;
            }
            Value::Sequence(values) => {
                return values.last().map(|v| self.receivers(v)).unwrap_or_default();
            }
            Value::Assign(_, v) => return self.receivers(v),
            _ => scopes::attribute_key(base)
                .map(|(key, scope)| self.saved(key, Some(scope)))
                .unwrap_or_default(),
        }
    }

    fn results(&self, owners: Vec<&str>, name: &str) -> Vec<&'static str> {
        named(name)
            .filter(|g| owners.contains(&g.owner))
            .filter_map(Getter::receiver_type)
            .collect()
    }
}

pub(super) fn keys(owner: &'static str) -> impl Iterator<Item = &'static str> {
    GETTERS
        .iter()
        .filter(move |g| g.owner == owner)
        .map(|g| g.key)
}

pub(super) fn named(key: &str) -> impl Iterator<Item = &'static Getter> + '_ {
    GETTERS.iter().filter(move |g| g.key == key)
}

impl Getter {
    fn receiver_type(&self) -> Option<&'static str> {
        let ty = self.ty.strip_prefix('L')?.strip_suffix(';')?;
        GETTERS.iter().any(|g| g.owner == ty).then_some(ty)
    }

    pub(super) fn is_string(&self) -> bool {
        self.ty == TEXT
    }
    pub(super) fn owner(&self) -> &'static str {
        self.owner
    }

    pub(super) fn emit(
        &self,
        pool: &mut Pool,
        code: &mut Code,
        helpers: &mut Helpers<'_>,
    ) -> Result<()> {
        match self.owner {
            OUT => {
                helpers.load_input(code, 3, false)?;
                if helpers.captures.is_some() {
                    code.indexed(0xc0, pool.class(OUT)?, 1, 1)?;
                }
            }
            PAGE => code.op(&[0x2a], 0, 1)?,
            REQ => code.op(&[0x2b], 0, 1)?,
            RES => {
                helpers.load_input(code, 2, false)?;
                if helpers.captures.is_some() {
                    code.indexed(0xc0, pool.class(RES)?, 1, 1)?;
                }
            }
            SESSION if !helpers.session => return code.op(&[0x01], 0, 1),
            SESSION => {
                scopes::receiver(pool, code, Scope::Session)?;
            }
            CONTEXT => {
                scopes::receiver(pool, code, Scope::Application)?;
            }
            CONFIG => {
                code.op(&[0x2a], 0, 1)?;
                code.indexed(
                    0xb6,
                    pool.member(
                        10,
                        super::super::servlet::HTTP,
                        "getServletConfig",
                        "()Ljakarta/servlet/ServletConfig;",
                    )?,
                    1,
                    1,
                )?;
            }
            _ => unreachable!(),
        }
        if self.receiver_type().is_some() {
            helpers.properties.servlet = true;
        }
        if self.ty == "[Ljakarta/servlet/http/Cookie;" {
            helpers.properties.cookies = true;
        }
        self.invoke(pool, code)
    }

    pub(super) fn invoke(&self, pool: &mut Pool, code: &mut Code) -> Result<()> {
        let width = if self.ty == "J" { 2 } else { 1 };
        let desc = format!("(){}", self.ty);
        if self.owner == OUT {
            code.indexed(0xb6, pool.member(10, OUT, self.name, &desc)?, 1, width)?;
        } else {
            interface(
                code,
                pool.member(11, self.owner, self.name, &desc)?,
                1,
                width,
            )?;
        }
        let wrapper = match self.ty {
            "I" => "java/lang/Integer",
            "J" => "java/lang/Long",
            "Z" => "java/lang/Boolean",
            _ => return Ok(()),
        };
        code.indexed(
            0xb8,
            pool.member(10, wrapper, "valueOf", &format!("({})L{wrapper};", self.ty))?,
            width,
            1,
        )
    }
}
