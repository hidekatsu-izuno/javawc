use std::collections::HashSet;

use anyhow::{Context, Result, anyhow, ensure};
use serde_json::{Value, json};

use super::{DISPATCH_REQUEST, DISPATCH_TYPES};

pub struct ServletMappings {
    pub routes: Vec<(i32, String)>,
    pub names: Vec<String>,
    pub error_pages: Vec<(u16, String)>,
    pub filters: Vec<FilterMapping>,
    pub sessions: SessionSettings,
    pub request_encoding: Option<String>,
    pub multipart: Vec<(i32, MultipartConfig)>,
    pub async_servlets: Vec<i32>,
    pub async_filters: Vec<i32>,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MultipartConfig {
    pub location: String,
    pub max_file_size: i64,
    pub max_request_size: i64,
    pub file_size_threshold: i32,
}

impl Default for MultipartConfig {
    fn default() -> Self {
        Self {
            location: String::new(),
            max_file_size: -1,
            max_request_size: -1,
            file_size_threshold: 0,
        }
    }
}

#[derive(PartialEq, Eq)]
pub struct SessionSettings {
    pub timeout_seconds: i32,
    pub cookies: bool,
    pub cookie_name: String,
    pub cookie_attributes: Vec<(String, String)>,
    pub url_parameter: Option<String>,
}

impl Default for SessionSettings {
    fn default() -> Self {
        Self {
            timeout_seconds: 30 * 60,
            cookies: true,
            cookie_name: "JSESSIONID".into(),
            cookie_attributes: Vec::new(),
            url_parameter: None,
        }
    }
}

pub struct FilterMapping {
    pub filter: i32,
    pub target: FilterTarget,
    pub dispatchers: u8,
}

pub enum FilterTarget {
    Path(String),
    Servlet(i32),
    AnyServlet,
}

impl ServletMappings {
    pub fn encode(&self) -> Result<Vec<u8>> {
        if self.names.is_empty()
            && self.error_pages.is_empty()
            && self.filters.is_empty()
            && self.sessions == SessionSettings::default()
            && self.request_encoding.is_none()
            && self.multipart.is_empty()
            && self.async_servlets.is_empty()
            && self.async_filters.is_empty()
        {
            return Ok(serde_json::to_vec(&self.routes)?);
        }
        let filters: Vec<_> = self
            .filters
            .iter()
            .map(|mapping| {
                let target = match &mapping.target {
                    FilterTarget::Path(pattern) => json!(pattern),
                    FilterTarget::Servlet(servlet) => json!(servlet),
                    FilterTarget::AnyServlet => Value::Null,
                };
                if mapping.dispatchers == 1 << DISPATCH_REQUEST {
                    json!((mapping.filter, target))
                } else {
                    json!((mapping.filter, target, mapping.dispatchers))
                }
            })
            .collect();
        Ok(serde_json::to_vec(&json!({
            "routes": self.routes,
            "names": self.names,
            "errors": self.error_pages,
            "filters": filters,
            "sessions": (
                self.sessions.timeout_seconds,
                self.sessions.cookies,
                &self.sessions.cookie_name,
                &self.sessions.cookie_attributes,
            ),
            "session-url-parameter": self.sessions.url_parameter,
            "request-encoding": self.request_encoding,
            "multipart": self.multipart,
            "async-servlets": self.async_servlets,
            "async-filters": self.async_filters,
        }))?)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let value: Value = serde_json::from_slice(bytes)?;
        // Early binaries stored the Servlet routes as a bare array.
        let mut sessions = SessionSettings::default();
        let mut names = Vec::new();
        let mut error_pages = Vec::new();
        let mut request_encoding = None;
        let mut multipart: Vec<(i32, MultipartConfig)> = Vec::new();
        let mut async_servlets = Vec::<i32>::new();
        let mut async_filters = Vec::<i32>::new();
        let (routes, filters) = if let Value::Object(mut fields) = value {
            if let Some(settings) = fields.remove("sessions") {
                let (timeout_seconds, cookies, cookie_name, cookie_attributes) =
                    serde_json::from_value(settings)?;
                sessions = SessionSettings {
                    timeout_seconds,
                    cookies,
                    cookie_name,
                    cookie_attributes,
                    ..sessions
                };
            }
            // Artifacts without this field only supported cookie tracking.
            if let Some(parameter) = fields.remove("session-url-parameter") {
                sessions.url_parameter = serde_json::from_value(parameter)?;
            }
            let routes = fields.remove("routes").context("missing Servlet routes")?;
            if let Some(value) = fields.remove("names") {
                names = serde_json::from_value(value)?;
            }
            if let Some(value) = fields.remove("errors") {
                error_pages = serde_json::from_value(value)?;
            }
            if let Some(value) = fields.remove("request-encoding") {
                request_encoding = serde_json::from_value(value)?;
            }
            if let Some(value) = fields.remove("async-servlets") {
                async_servlets = serde_json::from_value(value)?;
                ensure!(
                    async_servlets
                        .iter()
                        .all(|&slot| slot >= 0 && (slot as usize) < names.len()),
                    "invalid asynchronous Servlet slot"
                );
            }
            if let Some(value) = fields.remove("async-filters") {
                async_filters = serde_json::from_value(value)?;
                ensure!(
                    async_filters.iter().all(|&slot| slot >= 0),
                    "invalid asynchronous filter slot"
                );
            }
            if let Some(value) = fields.remove("multipart") {
                multipart = serde_json::from_value(value)?;
                let mut registered = HashSet::new();
                for (slot, config) in &multipart {
                    ensure!(
                        *slot >= 0
                            && (*slot as usize) < names.len()
                            && registered.insert(*slot)
                            && config.file_size_threshold >= 0
                            && config.max_file_size >= -1
                            && config.max_request_size >= -1,
                        "invalid Servlet multipart configuration"
                    );
                }
            }
            let wire = fields
                .remove("filters")
                .context("missing filter mappings")?;
            let entries: Vec<Vec<Value>> = serde_json::from_value(wire)?;
            let filters = entries
                .into_iter()
                .map(|mut values| {
                    let dispatchers = match values.len() {
                        2 => 1 << DISPATCH_REQUEST,
                        3 => serde_json::from_value(values.pop().unwrap())?,
                        _ => return Err(anyhow!("invalid filter mapping")),
                    };
                    ensure!(
                        dispatchers != 0 && dispatchers < (1 << DISPATCH_TYPES.len()),
                        "invalid filter dispatcher mask"
                    );
                    let target = values.pop().unwrap();
                    let filter: i32 = serde_json::from_value(values.pop().unwrap())?;
                    ensure!(filter >= 0, "negative filter index");
                    let target = match target {
                        Value::Null => FilterTarget::AnyServlet,
                        Value::String(path) => FilterTarget::Path(path),
                        Value::Number(slot) => {
                            let slot = slot.as_u64().context("invalid filter Servlet index")?;
                            FilterTarget::Servlet(i32::try_from(slot)?)
                        }
                        _ => return Err(anyhow!("invalid filter mapping target")),
                    };
                    Ok(FilterMapping {
                        filter,
                        target,
                        dispatchers,
                    })
                })
                .collect::<Result<_>>()?;
            (routes, filters)
        } else {
            (value, Vec::new())
        };
        Ok(Self {
            routes: serde_json::from_value(routes)?,
            names,
            error_pages,
            filters,
            sessions,
            request_encoding,
            multipart,
            async_servlets,
            async_filters,
        })
    }

    pub fn filter_chain(&self, servlet: i32, request_path: &str) -> Vec<i32> {
        self.dispatch_filters(servlet, Some(request_path), DISPATCH_REQUEST)
    }

    pub fn error_page(&self, status: u16) -> Option<&str> {
        self.error_pages
            .iter()
            .find(|(code, _)| *code == status)
            .or_else(|| self.error_pages.iter().find(|(code, _)| *code == 0))
            .map(|(_, path)| path.as_str())
    }

    pub fn dispatch_filters(&self, servlet: i32, path: Option<&str>, dispatcher: i32) -> Vec<i32> {
        let mut seen = HashSet::new();
        let mask = 1u8.checked_shl(dispatcher as u32).unwrap_or_default();
        self.filters
            .iter()
            .filter(|mapping| {
                if mapping.dispatchers & mask == 0 {
                    return false;
                }
                let applies = match &mapping.target {
                    FilterTarget::Path(pattern) => {
                        path.is_some_and(|path| matches_path(pattern, path))
                    }
                    FilterTarget::Servlet(target) => *target == servlet,
                    FilterTarget::AnyServlet => true,
                };
                applies && seen.insert(mapping.filter)
            })
            .map(|mapping| mapping.filter)
            .collect()
    }
}

pub(crate) fn matches_path(pattern: &str, path: &str) -> bool {
    if pattern == path || pattern.is_empty() && path == "/" || pattern == "/*" {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix("/*") {
        return path
            .strip_prefix(prefix)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with('/'));
    }
    if let Some(extension) = pattern
        .strip_prefix("*.")
        .filter(|suffix| !suffix.is_empty())
    {
        return path
            .rsplit('/')
            .next()
            .and_then(|segment| segment.rsplit_once('.'))
            .is_some_and(|(_, suffix)| suffix == extension);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{FilterMapping, FilterTarget::*, ServletMappings, SessionSettings};
    use crate::wasm::archive_runtime::{DISPATCH_FORWARD, DISPATCH_INCLUDE, DISPATCH_REQUEST};

    #[test]
    fn retains_dispatchers_and_named_routes_in_binary_metadata() {
        let mappings = ServletMappings {
            routes: vec![(0, "/path".into())],
            names: vec!["example".into()],
            error_pages: vec![(0, "/default".into()), (404, "/path".into())],
            filters: vec![
                FilterMapping {
                    filter: 0,
                    target: Path("/path".into()),
                    dispatchers: (1 << DISPATCH_REQUEST) | (1 << DISPATCH_FORWARD),
                },
                FilterMapping {
                    filter: 1,
                    target: Servlet(0),
                    dispatchers: (1 << DISPATCH_FORWARD) | (1 << DISPATCH_INCLUDE),
                },
            ],
            sessions: SessionSettings::default(),
            request_encoding: Some("UTF-8".into()),
            multipart: vec![(0, super::MultipartConfig::default())],
            async_servlets: vec![0],
            async_filters: vec![1],
        };
        let mappings = ServletMappings::decode(&mappings.encode().unwrap()).unwrap();
        assert_eq!(mappings.names, ["example"]);
        assert_eq!(mappings.request_encoding.as_deref(), Some("UTF-8"));
        assert_eq!(mappings.multipart, [(0, super::MultipartConfig::default())]);
        assert_eq!(mappings.async_servlets, [0]);
        assert_eq!(mappings.async_filters, [1]);
        assert_eq!(mappings.error_page(404), Some("/path"));
        assert_eq!(mappings.error_page(500), Some("/default"));
        assert_eq!(mappings.filter_chain(0, "/path"), [0]);
        assert_eq!(
            mappings.dispatch_filters(0, Some("/path"), DISPATCH_FORWARD),
            [0, 1]
        );
        assert_eq!(mappings.dispatch_filters(0, None, DISPATCH_FORWARD), [1]);
        assert_eq!(
            mappings.dispatch_filters(0, Some("/path"), DISPATCH_INCLUDE),
            [1]
        );
    }

    #[test]
    fn reads_filter_mappings_in_order_and_deduplicates_matching_declarations() {
        let mappings = ServletMappings {
            routes: vec![(0, "/".into())],
            names: Vec::new(),
            error_pages: Vec::new(),
            filters: [
                (0, Path("/p/*".into())),
                (1, Path("*.json".into())),
                (2, Path("".into())),
                (3, Path("/".into())),
                (4, Servlet(0)),
                (0, Servlet(0)),
                (5, AnyServlet),
            ]
            .into_iter()
            .map(|(filter, target)| FilterMapping {
                filter,
                target,
                dispatchers: 1 << super::DISPATCH_REQUEST,
            })
            .collect(),
            sessions: SessionSettings {
                timeout_seconds: 420,
                cookies: true,
                cookie_name: "WARSESSION".into(),
                cookie_attributes: vec![("HttpOnly".into(), "true".into())],
                url_parameter: Some("WARSESSION".into()),
            },
            request_encoding: None,
            multipart: Vec::new(),
            async_servlets: Vec::new(),
            async_filters: Vec::new(),
        };
        let decoded = ServletMappings::decode(&mappings.encode().unwrap()).unwrap();
        assert_eq!(decoded.routes, mappings.routes);
        assert!(decoded.sessions == mappings.sessions);
        assert_eq!(decoded.filter_chain(0, "/p/item.json"), [0, 1, 4, 5]);
        assert_eq!(decoded.filter_chain(0, "/prefix.json/path"), [4, 0, 5]);
        assert_eq!(decoded.filter_chain(0, "/"), [2, 3, 4, 0, 5]);
        assert_eq!(decoded.filter_chain(1, "/p"), [0, 5]);

        let old = ServletMappings::decode(br#"[[0,"/"]]"#).unwrap();
        assert_eq!(old.routes, mappings.routes);
        assert!(old.sessions == SessionSettings::default());
        assert!(old.filter_chain(0, "/p/item.json").is_empty());
        let cookie_only = ServletMappings::decode(
            br#"{"routes":[[0,"/"]],"filters":[],"sessions":[420,true,"WARSESSION",[]]}"#,
        )
        .unwrap();
        assert!(cookie_only.sessions.url_parameter.is_none());
        assert!(cookie_only.sessions.cookies);
        assert_eq!(cookie_only.sessions.cookie_name, "WARSESSION");
    }
}
