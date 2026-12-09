//! Synchronous redispatch of an active Servlet request.

use std::borrow::Cow;

use javawc::wasm::archive_runtime::{self as abi, Import, MultipartConfig, ServletMappings, web};
use wasmtime::{Caller, Linker};

use super::{Exchange, GuestArray, Host, active, char_array, string};
use crate::runtime_cli::{servlet_path, servlet_routing::Mappings};

pub(super) struct Routing {
    paths: Mappings,
    deployment: ServletMappings,
    pub(super) web: Option<web::Resources>,
}

impl Routing {
    pub(super) fn new(
        deployment: ServletMappings,
        web: Option<web::Resources>,
    ) -> anyhow::Result<Self> {
        let mut paths = Mappings::default();
        for (index, (_, pattern)) in deployment.routes.iter().enumerate() {
            paths.insert(
                &pattern.encode_utf16().collect::<Vec<_>>(),
                i32::try_from(index)?,
            );
        }
        Ok(Self {
            paths,
            deployment,
            web,
        })
    }

    pub(super) fn request_encoding(&self) -> Option<&str> {
        self.deployment.request_encoding.as_deref()
    }

    pub(super) fn multipart_config(&self, servlet: i32) -> Option<&MultipartConfig> {
        self.deployment
            .multipart
            .iter()
            .find_map(|(slot, config)| (*slot == servlet).then_some(config))
    }

    fn application(&self, path: &str) -> Option<(i32, &str)> {
        let route = self
            .paths
            .select(&path.encode_utf16().collect::<Vec<_>>())?;
        let (servlet, pattern) = &self.deployment.routes[route as usize];
        Some((*servlet, pattern))
    }

    pub(super) fn select<'a>(
        &'a self,
        path: &'a str,
        internal: bool,
    ) -> Option<(i32, &'a str, Cow<'a, str>)> {
        if !internal && protected(path) {
            return None;
        }
        let application = self.application(path);
        let default = (web::DEFAULT_SERVLET, "/");
        if let Some(web) = self.web.as_ref()
            && application.is_none_or(|(_, pattern)| pattern == "/")
        {
            if path.ends_with('/') {
                let candidates: Vec<_> = web
                    .welcome
                    .iter()
                    .map(|name| format!("{path}{name}"))
                    .filter(|mapped| internal || !protected(mapped))
                    .collect();
                for mapped in &candidates {
                    if web.static_file(mapped).is_some() {
                        let (servlet, pattern) = self.application(mapped).unwrap_or(default);
                        return Some((servlet, pattern, Cow::Owned(mapped.clone())));
                    }
                }
                for mapped in candidates {
                    if let Some((servlet, pattern)) = self
                        .application(&mapped)
                        .filter(|(_, pattern)| *pattern != "/")
                    {
                        return Some((servlet, pattern, Cow::Owned(mapped)));
                    }
                }
            }
            if application.is_none()
                && (web.static_file(path).is_some()
                    || web.directories.contains(path) && !path.ends_with('/'))
            {
                return Some((default.0, default.1, Cow::Borrowed(path)));
            }
        }
        application.map(|(servlet, pattern)| (servlet, pattern, Cow::Borrowed(path)))
    }

    pub(super) fn filters(&self, servlet: i32, path: Option<&str>, kind: i32) -> Vec<i32> {
        self.deployment.dispatch_filters(servlet, path, kind)
    }

    pub(super) fn async_supported(&self, servlet: i32, filters: &[i32]) -> bool {
        self.deployment.async_servlets.contains(&servlet)
            && filters
                .iter()
                .all(|filter| self.deployment.async_filters.contains(filter))
    }

    pub(super) fn name(&self, servlet: i32) -> &str {
        if servlet == web::DEFAULT_SERVLET {
            return "default";
        }
        self.deployment
            .names
            .get(servlet as usize)
            .map_or("", String::as_str)
    }

    pub(super) fn error_page(&self, status: u16) -> Option<&str> {
        self.deployment.error_page(status)
    }

    fn named(&self, name: &str) -> Option<i32> {
        self.deployment
            .names
            .iter()
            .position(|candidate| name == candidate)
            .and_then(|index| i32::try_from(index).ok())
            .or_else(|| (name == "default" && self.web.is_some()).then_some(web::DEFAULT_SERVLET))
    }

    pub(super) fn destination(
        &self,
        target: &str,
        named: bool,
        kind: i32,
    ) -> Option<(i32, Option<RequestPath>, Vec<i32>)> {
        if named {
            let servlet = self.named(target)?;
            return Some((servlet, None, self.filters(servlet, None, kind)));
        }
        let path = servlet_path::canonical(target)?;
        let (servlet, pattern, mapped) = self.select(&path, true)?;
        let (uri, query) = target
            .split_once('?')
            .map_or((target, None), |(uri, query)| (uri, Some(query)));
        let view = RequestPath::new(uri, query, &mapped, pattern, self.name(servlet));
        Some((
            servlet,
            Some(view),
            self.filters(servlet, Some(&mapped), kind),
        ))
    }
}

fn protected(path: &str) -> bool {
    path.strip_prefix('/')
        .and_then(|path| path.split('/').next())
        .is_some_and(|first| {
            first.eq_ignore_ascii_case("WEB-INF") || first.eq_ignore_ascii_case("META-INF")
        })
}

#[derive(Clone)]
pub(super) struct RequestPath {
    pub(super) uri: String,
    pub(super) mapped: String,
    pub(super) query: Option<String>,
    pub(super) servlet_path: String,
    pub(super) path_info: Option<String>,
    pattern: String,
    pub(super) servlet: String,
}

impl RequestPath {
    pub(super) fn new(
        uri: &str,
        query: Option<&str>,
        mapped: &str,
        pattern: &str,
        servlet: &str,
    ) -> Self {
        let (servlet_path, path_info) = if pattern.is_empty() {
            (String::new(), Some("/".to_owned()))
        } else if let Some(prefix) = pattern.strip_suffix("/*") {
            (
                prefix.to_owned(),
                mapped
                    .strip_prefix(prefix)
                    .filter(|part| !part.is_empty())
                    .map(str::to_owned),
            )
        } else {
            (mapped.to_owned(), None)
        };
        Self {
            uri: uri.to_owned(),
            mapped: mapped.to_owned(),
            query: query.map(str::to_owned),
            servlet_path,
            path_info,
            pattern: pattern.to_owned(),
            servlet: servlet.to_owned(),
        }
    }

    fn attribute(&self, name: &str) -> Option<&str> {
        match name {
            "request_uri" => Some(&self.uri),
            "context_path" => Some(""),
            "servlet_path" => Some(&self.servlet_path),
            "path_info" => self.path_info.as_deref(),
            "query_string" => self.query.as_deref(),
            _ => None,
        }
    }

    fn mapping(&self, field: i32) -> Option<&str> {
        let (kind, value) = match self.pattern.as_str() {
            "" => ("CONTEXT_ROOT", Some("")),
            "/" => ("DEFAULT", Some("")),
            pattern if pattern.ends_with("/*") => {
                ("PATH", self.path_info.as_deref().map(without_slash))
            }
            pattern if pattern.starts_with("*.") => (
                "EXTENSION",
                self.servlet_path
                    .rsplit_once('.')
                    .map(|(stem, _)| without_slash(stem)),
            ),
            _ => ("EXACT", Some(without_slash(&self.servlet_path))),
        };
        match field {
            abi::SERVLET_MAPPING_PATTERN => Some(&self.pattern),
            abi::SERVLET_MAPPING_NAME => Some(&self.servlet),
            abi::SERVLET_MAPPING_KIND => Some(kind),
            abi::SERVLET_MAPPING_VALUE => value,
            _ => None,
        }
    }
}

fn without_slash(path: &str) -> &str {
    path.strip_prefix('/').unwrap_or(path)
}

pub(super) struct Dispatch {
    kind: i32,
    filters: Vec<i32>,
    query: Option<String>,
    forwarded_from: Option<RequestPath>,
    included_path: Option<RequestPath>,
    async_allowed: bool,
}

impl Exchange {
    pub(super) fn including(&self) -> bool {
        self.dispatches
            .iter()
            .any(|dispatch| dispatch.kind == abi::DISPATCH_INCLUDE)
    }

    pub(super) fn parameters(&self) -> impl Iterator<Item = &str> {
        self.dispatch_queries().chain(self.original_query())
    }

    pub(super) fn original_query(&self) -> Option<&str> {
        self.original_path().unwrap_or(&self.view).query.as_deref()
    }

    pub(super) fn dispatch_queries(&self) -> impl Iterator<Item = &str> {
        self.dispatches
            .iter()
            .rev()
            .filter_map(|frame| frame.query.as_deref())
    }

    pub(super) fn dispatch_attribute(&self, name: &str, remap: bool) -> Option<&str> {
        let name = name.strip_prefix("jakarta.servlet.").or_else(|| {
            if remap {
                name.strip_prefix("javax.servlet.")
            } else {
                None
            }
        })?;
        if let Some(attribute) = name.strip_prefix("async.") {
            return self.async_original.as_ref()?.attribute(attribute);
        }
        let (scope, field) = name.split_once('.')?;
        match scope {
            "forward" => self.forward_path(),
            "include" => self.included_path(),
            _ => None,
        }?
        .attribute(field)
    }

    pub(super) fn mapping_text(&self, field: i32, scope: &str) -> Option<&str> {
        match scope {
            "current" => Some(&self.view),
            "forward" => self.forward_path(),
            "include" => self.included_path(),
            "async" => self.async_original.as_ref(),
            _ => None,
        }?
        .mapping(field)
    }

    fn original_path(&self) -> Option<&RequestPath> {
        self.dispatches
            .iter()
            .find_map(|frame| frame.forwarded_from.as_ref())
    }

    fn forward_path(&self) -> Option<&RequestPath> {
        self.dispatches
            .iter()
            .filter(|frame| frame.kind == abi::DISPATCH_FORWARD)
            .find_map(|frame| frame.forwarded_from.as_ref())
    }

    pub(super) fn included_path(&self) -> Option<&RequestPath> {
        self.dispatches
            .iter()
            .rev()
            .take_while(|frame| frame.kind == abi::DISPATCH_INCLUDE)
            .find_map(|frame| frame.included_path.as_ref())
    }

    fn dispatch_type(&self) -> i32 {
        self.dispatches
            .last()
            .map_or(abi::DISPATCH_REQUEST, |frame| frame.kind)
    }

    pub(super) fn begin_dispatch(
        &mut self,
        kind: i32,
        target: Option<RequestPath>,
        filters: Vec<i32>,
    ) {
        let mut frame = Dispatch {
            kind,
            filters: std::mem::replace(&mut self.filters, filters),
            query: target.as_ref().and_then(|path| path.query.clone()),
            forwarded_from: None,
            included_path: None,
            async_allowed: self.async_allowed,
        };
        if matches!(kind, abi::DISPATCH_FORWARD | abi::DISPATCH_ERROR) {
            self.body.clear();
            if let Some(mut target) = target {
                if target.query.is_none() {
                    target.query.clone_from(&self.view.query);
                }
                frame.forwarded_from = Some(std::mem::replace(&mut self.view, target));
            }
        } else if kind == abi::DISPATCH_ASYNC {
            if let Some(target) = target {
                frame.forwarded_from = Some(std::mem::replace(&mut self.view, target));
            }
        } else {
            frame.included_path = target;
        }
        self.dispatches.push(frame);
    }

    pub(super) fn end_dispatch(&mut self, succeeded: bool) {
        if let Some(frame) = self.dispatches.pop() {
            self.filters = frame.filters;
            self.async_allowed = frame.async_allowed;
            if let Some(original) = frame.forwarded_from {
                self.view = original;
            }
            if succeeded && frame.kind == abi::DISPATCH_FORWARD && self.pending_error.is_none() {
                self.committed = true;
                self.closed = true;
            }
        }
    }
}

pub(super) fn link(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    linker.func_wrap(abi::MODULE, Import::ServletDispatcherTarget.name(), target)?;
    linker.func_wrap(abi::MODULE, Import::ServletDispatchBegin.name(), begin)?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletDispatchEnd.name(),
        |mut caller: Caller<'_, Host>, token: i64, succeeded: i32| -> wasmtime::Result<()> {
            if let Some(exchange) = active(&mut caller, token) {
                exchange.end_dispatch(succeeded != 0);
            }
            super::flush_pending(&mut caller, token)?;
            Ok(())
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::ServletDispatchType.name(),
        |mut caller: Caller<'_, Host>, token: i64| {
            active(&mut caller, token)
                .map_or(abi::DISPATCH_REQUEST, |exchange| exchange.dispatch_type())
        },
    )?;
    Ok(())
}

fn target(
    mut caller: Caller<'_, Host>,
    token: i64,
    mode: i32,
    raw: GuestArray,
) -> wasmtime::Result<Option<GuestArray>> {
    let raw_path = string(&mut caller, &raw)?;
    if mode == abi::DISPATCH_NAMED {
        return Ok(caller.data().routing.named(&raw_path).map(|_| raw));
    }
    let canonical = match mode {
        abi::DISPATCH_ABSOLUTE if raw_path.is_empty() => Cow::Borrowed("/"),
        abi::DISPATCH_ABSOLUTE if raw_path.starts_with('/') => Cow::Borrowed(raw_path.as_str()),
        abi::DISPATCH_RELATIVE => {
            let path = raw_path
                .split_once('#')
                .map_or(raw_path.as_str(), |(path, _)| path);
            if path.starts_with('/') {
                Cow::Borrowed(path)
            } else {
                let Some(exchange) = active(&mut caller, token) else {
                    return Ok(None);
                };
                let current = &exchange.included_path().unwrap_or(&exchange.view).uri;
                let prefix = current.rsplit_once('/').map_or("", |(prefix, _)| prefix);
                Cow::Owned(format!("{prefix}/{path}"))
            }
        }
        _ => return Ok(None),
    };
    if servlet_path::canonical(&canonical).is_none() {
        return Ok(None);
    }
    char_array(&mut caller, &raw, canonical.encode_utf16()).map(Some)
}

fn begin(
    mut caller: Caller<'_, Host>,
    token: i64,
    raw: GuestArray,
    mode: i32,
    kind: i32,
) -> wasmtime::Result<i32> {
    let Some(exchange) = active(&mut caller, token) else {
        return Ok(abi::DISPATCH_INACTIVE);
    };
    if kind == abi::DISPATCH_FORWARD && exchange.is_committed() {
        return Ok(abi::DISPATCH_COMMITTED);
    }
    if !matches!(kind, abi::DISPATCH_FORWARD | abi::DISPATCH_INCLUDE) {
        return Ok(abi::DISPATCH_INACTIVE);
    }
    let path = string(&mut caller, &raw)?;
    let destination = caller
        .data()
        .routing
        .destination(&path, mode == abi::DISPATCH_NAMED, kind);
    let allowed = destination
        .as_ref()
        .is_some_and(|(slot, _, filters)| caller.data().routing.async_supported(*slot, filters));
    let exchange = active(&mut caller, token).expect("active request");
    let Some((servlet, target, filters)) = destination else {
        if kind == abi::DISPATCH_FORWARD {
            exchange.send_error(
                404,
                Some(super::error::missing_resource(
                    path.split('?').next().unwrap(),
                )),
            );
        }
        return Ok(abi::DISPATCH_NOT_FOUND);
    };
    exchange.begin_dispatch(kind, target, filters);
    exchange.async_allowed &= allowed;
    Ok(servlet)
}
