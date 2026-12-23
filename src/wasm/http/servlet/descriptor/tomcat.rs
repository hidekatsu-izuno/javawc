//! Tomcat deployment settings from the outer WAR only.
use super::{
    CompileError, Document, Node, Parameters, Result, archive_runtime::TomcatContext, web,
};

const PATH: &str = "/META-INF/context.xml";

fn invalid(error: impl std::fmt::Display) -> CompileError {
    CompileError::Input(format!("META-INF/context.xml: {error}"))
}

fn boolean(node: Node<'_>, name: &str) -> Result<Option<bool>> {
    node.view()
        .get_attribute(name)
        .map(|value| match value.trim().to_ascii_lowercase().as_str() {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(invalid(format!("expected true or false for {name}"))),
        })
        .transpose()
}

pub(super) fn read(web: &web::Resources, params: &mut Parameters) -> Result<TomcatContext> {
    let Some(file) = web
        .files
        .get(PATH)
        .filter(|_| !web.origins.contains_key(PATH))
    else {
        return Ok(TomcatContext::default());
    };
    let xml = std::str::from_utf8(&file.bytes).map_err(invalid)?;
    let doc = Document::parse(xml.trim_start_matches('\u{feff}')).map_err(invalid)?;
    let root = doc.root_element();
    if !root.has_tag_name("Context") {
        return Err(invalid("expected a Context root element"));
    }
    for child in root.children().filter(|node| node.is_element()) {
        let view = child.view();
        match view.get_name().as_str() {
            "Parameter" => {
                let name = view
                    .get_attribute("name")
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| invalid("missing Parameter name"))?;
                let value = view
                    .get_attribute("value")
                    .ok_or_else(|| invalid("missing Parameter value"))?;
                let may_override = boolean(child, "override")?.unwrap_or(true);
                if let Some((_, old)) = params.iter_mut().find(|(key, _)| *key == name) {
                    if !may_override {
                        *old = value;
                    }
                } else {
                    params.push((name, value));
                }
            }
            // Recompiling the archive replaces automatic reloads.
            "WatchedResource" => {}
            name => return Err(invalid(format!("unsupported Context child {name}"))),
        }
    }
    let view = root.view();
    let attribute = |name: &str| view.get_attribute(name).filter(|s| !s.is_empty());
    Ok(TomcatContext {
        context_get_resource_requires_slash: boolean(root, "contextGetResourceRequiresSlash")?,
        send_redirect_body: boolean(root, "sendRedirectBody")?,
        use_relative_redirects: boolean(root, "useRelativeRedirects")?,
        cookies: boolean(root, "cookies")?,
        session_cookie_name: attribute("sessionCookieName"),
        session_cookie_path: attribute("sessionCookiePath"),
        session_cookie_domain: attribute("sessionCookieDomain"),
        session_cookie_path_uses_trailing_slash: boolean(
            root,
            "sessionCookiePathUsesTrailingSlash",
        )?,
        use_http_only: boolean(root, "useHttpOnly")?,
    })
}
