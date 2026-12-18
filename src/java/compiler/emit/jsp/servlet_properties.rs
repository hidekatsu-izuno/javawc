//! Resolve known pageContext getters at translation time. Saved references
//! use the same descriptors after checking the receiver's Servlet interface.
use super::{
    CONTEXT, Code, Helpers, Pool, REQ, RES, Scope, Value, interface,
    scopes::{self, SESSION},
};
use anyhow::{Result, bail};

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
        contextPath: getContextPath => TEXT,
        requestURI: getRequestURI => TEXT,
        requestURL: getRequestURL => "Ljava/lang/StringBuffer;",
        servletPath: getServletPath => TEXT,
        pathInfo: getPathInfo => TEXT,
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
    RES => {
        status: getStatus => "I",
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
    CONTEXT => {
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
        let owner = match base {
            "pageContext.page" if matches!(key, "servletInfo" | "servletConfig") => PAGE,
            "pageContext.out" => OUT,
            "pageContext.request" => REQ,
            "pageContext.response" => RES,
            "pageContext.session" => SESSION,
            "pageContext.servletConfig" => CONFIG,
            "pageContext.servletContext" => CONTEXT,
            _ => return Ok(None),
        };
        let Some(getter) = GETTERS.iter().find(|g| g.owner == owner && g.key == key) else {
            bail!("unsupported EL expression {base}.{key}")
        };
        Ok(Some(Self::ServletProperty(getter)))
    }
}

pub(super) fn named(key: &str) -> impl Iterator<Item = &'static Getter> + '_ {
    GETTERS.iter().filter(move |g| g.key == key)
}

impl Getter {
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
        if matches!(
            self.ty,
            APPLICATION | "Ljakarta/servlet/http/HttpSession;" | "Ljakarta/servlet/ServletConfig;"
        ) {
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
