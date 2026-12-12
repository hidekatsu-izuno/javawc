//! Read URL security constraints and combine the HTTP methods of each pattern.

use std::collections::{BTreeMap, BTreeSet};

use roxmltree::Node;

use super::{children, invalid, read_pattern, required, single_element, text};
use crate::wasm::{
    Result,
    archive_runtime::{
        ServletAccess, ServletDescriptorSecurity, ServletRoleConstraint, ServletTransportPolicy,
    },
};

pub(super) struct Constraint {
    collections: Vec<Collection>,
    roles: Option<Vec<String>>,
    protected_transport: bool,
}

struct Collection {
    patterns: Vec<String>,
    methods: Methods,
}

enum Methods {
    All,
    Listed(Vec<String>),
    Omitted(Vec<String>),
}

impl Methods {
    fn exceptions(&self) -> &[String] {
        match self {
            Self::All => &[],
            Self::Listed(methods) | Self::Omitted(methods) => methods,
        }
    }

    fn covers(&self, method: Option<&str>) -> bool {
        match self {
            Self::All => true,
            Self::Listed(methods) => {
                method.is_some_and(|method| methods.iter().any(|item| item == method))
            }
            Self::Omitted(methods) => {
                method.is_none_or(|method| methods.iter().all(|item| item != method))
            }
        }
    }
}

pub(super) fn read(root: Node<'_, '_>) -> Result<Vec<Constraint>> {
    children(root, "security-constraint")
        .map(|node| {
            let roles = single_element(node, "auth-constraint")?
                .map(|auth| children(auth, "role-name").map(role_name).collect())
                .transpose()?;
            let protected_transport = match single_element(node, "user-data-constraint")? {
                None => false,
                Some(data) => match required(data, "transport-guarantee")?.as_str() {
                    "NONE" => false,
                    "INTEGRAL" | "CONFIDENTIAL" => true,
                    guarantee => {
                        return Err(invalid(format!(
                            "invalid transport guarantee {guarantee:?}"
                        )));
                    }
                },
            };
            let collections = children(node, "web-resource-collection")
                .map(Collection::read)
                .collect::<Result<Vec<_>>>()?;
            if collections.is_empty() {
                return Err(invalid(
                    "a security-constraint requires a web-resource-collection",
                ));
            }
            Ok(Constraint {
                collections,
                roles,
                protected_transport,
            })
        })
        .collect()
}

impl Collection {
    fn read(node: Node<'_, '_>) -> Result<Self> {
        let patterns = children(node, "url-pattern")
            .map(canonical_pattern)
            .collect::<Result<Vec<_>>>()?;
        if patterns.is_empty() {
            return Err(invalid("a web-resource-collection requires a url-pattern"));
        }
        let listed = children(node, "http-method")
            .map(method_name)
            .collect::<Result<Vec<_>>>()?;
        let omitted = children(node, "http-method-omission")
            .map(method_name)
            .collect::<Result<Vec<_>>>()?;
        let methods = match (listed.is_empty(), omitted.is_empty()) {
            (true, true) => Methods::All,
            (false, true) => Methods::Listed(listed),
            (true, false) => Methods::Omitted(omitted),
            (false, false) => {
                return Err(invalid(
                    "a web-resource-collection cannot mix http-method and http-method-omission",
                ));
            }
        };
        Ok(Self { patterns, methods })
    }
}

fn role_name(node: Node<'_, '_>) -> Result<String> {
    let value = text(node)?;
    let role = value.trim();
    if role.is_empty() {
        return Err(invalid("empty security role name"));
    }
    Ok(role.to_owned())
}

fn method_name(node: Node<'_, '_>) -> Result<String> {
    let value = text(node)?;
    let method = value.trim();
    hyper::Method::from_bytes(method.as_bytes()).map_err(|_| {
        invalid(format!(
            "invalid security constraint HTTP method {method:?}"
        ))
    })?;
    Ok(method.to_owned())
}

fn canonical_pattern(node: Node<'_, '_>) -> Result<String> {
    let pattern = read_pattern(node)?;
    let Some(path) = pattern.strip_prefix('/') else {
        return Ok(pattern);
    };
    let mut segments = Vec::new();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        match part {
            "." => {}
            ".." => {
                if segments.pop().is_none() {
                    return Err(invalid(format!(
                        "security URL pattern escapes the application {pattern:?}"
                    )));
                }
            }
            "" if parts.peek().is_some() => {}
            _ => segments.push(part),
        }
    }
    Ok(format!("/{}", segments.join("/")))
}

struct Rule<'a> {
    methods: &'a Methods,
    roles: Option<&'a [String]>,
    protected_transport: bool,
}

#[derive(Default)]
pub(super) struct Policies {
    pub access: Vec<(String, ServletDescriptorSecurity)>,
    pub protected_transport: Vec<(String, ServletTransportPolicy)>,
}

pub(super) fn policies(
    constraints: &[Constraint],
    declared_roles: &[String],
    annotated_roles: &[String],
    basic: bool,
) -> Result<Policies> {
    // Tomcat resolves ** when reading the descriptor, before processing
    // component annotations. The * constraint includes both sources.
    let literal_double_star = declared_roles.iter().any(|name| name == "**");
    let all_roles = declared_roles
        .iter()
        .chain(annotated_roles)
        .filter(|role| role.as_str() != "*")
        .collect::<BTreeSet<_>>();
    let mut groups = BTreeMap::<&str, Vec<Rule<'_>>>::new();
    for constraint in constraints {
        for collection in &constraint.collections {
            for pattern in &collection.patterns {
                groups.entry(pattern).or_default().push(Rule {
                    methods: &collection.methods,
                    roles: constraint.roles.as_deref(),
                    protected_transport: constraint.protected_transport,
                });
            }
        }
    }
    groups
        .into_iter()
        .try_fold(Policies::default(), |mut result, (pattern, rules)| {
            let default_access = combine(&rules, None, &all_roles, literal_double_star);
            let exceptions = rules
                .iter()
                .flat_map(|rule| rule.methods.exceptions())
                .collect::<BTreeSet<_>>();
            let methods = exceptions
                .iter()
                .filter_map(|&method| {
                    let access = combine(&rules, Some(method), &all_roles, literal_double_star);
                    (access != default_access).then(|| (method.clone(), access))
                })
                .collect::<Vec<_>>();
            if !basic
                && (default_access
                    .as_ref()
                    .is_some_and(ServletAccess::requires_authentication)
                    || methods.iter().any(|(_, access)| {
                        access
                            .as_ref()
                            .is_some_and(ServletAccess::requires_authentication)
                    }))
            {
                return Err(invalid(format!(
                    "security roles for {pattern:?} require a BASIC login-config"
                )));
            }
            result.access.push((
                pattern.to_owned(),
                ServletDescriptorSecurity {
                    default_access,
                    methods,
                },
            ));
            let required_by_default = protected_transport(&rules, None);
            let methods = exceptions
                .into_iter()
                .filter_map(|method| {
                    let required = protected_transport(&rules, Some(method));
                    (required != required_by_default).then(|| (method.clone(), required))
                })
                .collect::<Vec<_>>();
            if required_by_default || methods.iter().any(|(_, required)| *required) {
                result.protected_transport.push((
                    pattern.to_owned(),
                    ServletTransportPolicy {
                        default_access: required_by_default,
                        methods,
                    },
                ));
            }
            Ok(result)
        })
}

fn protected_transport(rules: &[Rule<'_>], method: Option<&str>) -> bool {
    let mut matching = rules.iter().filter(|rule| rule.methods.covers(method));
    matching.next().is_some_and(|rule| rule.protected_transport)
        && matching.all(|rule| rule.protected_transport)
}

fn combine(
    rules: &[Rule<'_>],
    method: Option<&str>,
    all_roles: &BTreeSet<&String>,
    literal_double_star: bool,
) -> Option<ServletAccess> {
    let mut permitted_without_auth = false;
    let mut has_auth = false;
    let mut any_authenticated = false;
    let mut all_declared = false;
    let mut allowed = BTreeSet::new();
    for rule in rules {
        if !rule.methods.covers(method) {
            continue;
        }
        let Some(roles) = rule.roles else {
            permitted_without_auth = true;
            continue;
        };
        if roles.is_empty() {
            return Some(ServletAccess::Denied(true));
        }
        has_auth = true;
        for role in roles.iter() {
            if role == "*" {
                all_declared = true;
                allowed.extend(all_roles.iter().copied());
            } else if role == "**" && !literal_double_star {
                any_authenticated = true;
            } else {
                allowed.insert(role);
            }
        }
    }
    if permitted_without_auth {
        Some(ServletAccess::Denied(false))
    } else if !has_auth {
        None
    } else {
        Some(ServletAccess::RoleConstraint(ServletRoleConstraint {
            roles: allowed.into_iter().cloned().collect(),
            any_authenticated,
            all_declared,
        }))
    }
}
