//! One URL precedence index for descriptor and annotation security.

mod coverage;

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use javawc::wasm::archive_runtime::{
    ServletAccess, ServletDescriptorSecurity, ServletSecurityPolicy, ServletTransportPolicy,
};

use crate::runtime_cli::servlet_routing::Mappings;

use coverage::{Uncovered, annotation_leaves_default_uncovered};

static DENIED_UNCOVERED: ServletAccess = ServletAccess::Denied(true);

#[derive(Default)]
pub(super) struct Index {
    urls: Mappings,
    policies: Vec<Policy>,
    by_servlet: HashMap<i32, i32>,
    descriptor_patterns: HashSet<Box<[u16]>>,
    deny_uncovered: bool,
    protected_transport: bool,
}

enum Policy {
    Annotation {
        transport: Option<ServletTransportPolicy>,
        policy: ServletSecurityPolicy,
        uncovered_default: bool,
    },
    Descriptor {
        access: ServletDescriptorSecurity,
        transport: Option<ServletTransportPolicy>,
    },
}

pub(super) struct Selected<'a> {
    pub access: &'a ServletAccess,
    pub protected_transport: bool,
}

impl Index {
    pub(super) fn new(
        annotations: Vec<(i32, ServletSecurityPolicy)>,
        descriptor: Vec<(String, ServletDescriptorSecurity)>,
        deny_uncovered: bool,
        protected_transport: Vec<(String, ServletTransportPolicy)>,
    ) -> Result<Self> {
        let mut index = Self {
            deny_uncovered,
            protected_transport: !protected_transport.is_empty(),
            ..Self::default()
        };
        // The first insertion wins an identical URL pattern. Register all
        // descriptor patterns before any mappings inherited from annotations.
        let mut transports: HashMap<_, _> = protected_transport.into_iter().collect();
        for (pattern, policy) in descriptor {
            if let Some(uncovered) = Uncovered::for_descriptor(&policy) {
                uncovered.report(&pattern, deny_uncovered);
            }
            let slot = index.push(Policy::Descriptor {
                access: policy,
                transport: transports.remove(&pattern),
            })?;
            let units: Box<[u16]> = pattern.encode_utf16().collect();
            index.urls.insert(&units, slot);
            index.descriptor_patterns.insert(units);
        }
        for (servlet, policy) in annotations {
            let uncovered_default = annotation_leaves_default_uncovered(&policy);
            let slot = index.push(Policy::Annotation {
                transport: None,
                policy,
                uncovered_default,
            })?;
            index.by_servlet.insert(servlet, slot);
        }
        Ok(index)
    }

    fn push(&mut self, policy: Policy) -> Result<i32> {
        let index = i32::try_from(self.policies.len())?;
        self.policies.push(policy);
        Ok(index)
    }

    pub(super) fn configured(&self) -> bool {
        !self.policies.is_empty()
    }

    pub(super) fn has_descriptor(&self) -> bool {
        !self.descriptor_patterns.is_empty()
    }

    pub(super) fn deny_uncovered(&self) -> bool {
        self.deny_uncovered
    }

    pub(super) fn has_protected_transport(&self) -> bool {
        self.protected_transport
    }

    // Expand only descriptor wildcards. Named constraints and the meaning
    // of an existing ** URL constraint were fixed during descriptor parsing.
    pub(super) fn declare_role(&mut self, role: &str) {
        for policy in &mut self.policies {
            let Policy::Descriptor { access, .. } = policy else {
                continue;
            };
            for rule in std::iter::once(&mut access.default_access)
                .chain(access.methods.iter_mut().map(|(_, access)| access))
            {
                if let Some(ServletAccess::RoleConstraint(rule)) = rule
                    && rule.all_declared
                    && !rule.roles.iter().any(|existing| existing == role)
                {
                    rule.roles.push(role.to_owned());
                }
            }
        }
    }

    pub(super) fn install(
        &mut self,
        servlet: i32,
        policy: ServletSecurityPolicy,
        transport: ServletTransportPolicy,
        routes: &[(i32, String)],
    ) -> Result<Vec<String>> {
        let protected =
            transport.default_access || transport.methods.iter().any(|(_, secure)| *secure);
        let uncovered_default = !transport.default_access
            && policy.default_access.is_unrestricted()
            && (protected || annotation_leaves_default_uncovered(&policy));
        let rule = Policy::Annotation {
            policy,
            uncovered_default,
            transport: protected.then_some(transport),
        };
        // URL mappings reference stable slots. Replace an earlier registration
        // or annotation in place so all aliases observe the same policy.
        if let Some(slot) = self.by_servlet.get(&servlet) {
            self.policies[*slot as usize] = rule;
        } else {
            let slot = self.push(rule)?;
            self.by_servlet.insert(servlet, slot);
        }
        let mut conflicts = Vec::new();
        for (owner, pattern) in routes {
            if *owner != servlet {
                continue;
            }
            let units: Vec<_> = pattern.encode_utf16().collect();
            if self.descriptor_patterns.contains(units.as_slice()) {
                conflicts.push(pattern.clone());
            } else {
                self.add_mapping(servlet, &units);
            }
        }
        Ok(conflicts)
    }

    pub(super) fn add_mapping(&mut self, servlet: i32, pattern: &[u16]) {
        if let Some(&slot) = self.by_servlet.get(&servlet) {
            if self.descriptor_patterns.contains(pattern) {
                return;
            }
            self.urls.insert(pattern, slot);
            if let Some(Policy::Annotation {
                policy,
                uncovered_default: true,
                ..
            }) = self.policies.get(slot as usize)
            {
                Uncovered::for_annotation(policy)
                    .report(&String::from_utf16_lossy(pattern), self.deny_uncovered);
            }
        }
    }

    pub(super) fn matches_descriptor(&self, path: &str) -> bool {
        self.has_descriptor() && matches!(self.select(path), Some(Policy::Descriptor { .. }))
    }

    pub(super) fn access(&self, path: &str, method: &str) -> Option<Selected<'_>> {
        let policy = self.select(path)?;
        let access = match policy {
            Policy::Annotation {
                policy,
                uncovered_default: true,
                ..
            } => policy
                .methods
                .iter()
                .find(|(name, _)| name == method)
                .map(|(_, access)| access),
            Policy::Annotation {
                policy,
                uncovered_default: false,
                ..
            } => Some(policy.access(method)),
            Policy::Descriptor { access, .. } => access.access(method).as_ref(),
        };
        if let Some(access) = access {
            let protected_transport = matches!(
                policy, Policy::Descriptor { transport: Some(transport), .. } | Policy::Annotation {transport:Some(transport), ..}
                    if *transport.access(method)
            );
            Some(Selected {
                access,
                protected_transport,
            })
        } else {
            self.deny_uncovered.then_some(Selected {
                access: &DENIED_UNCOVERED,
                protected_transport: false,
            })
        }
    }

    fn select(&self, path: &str) -> Option<&Policy> {
        if !self.configured() {
            return None;
        }
        let slot = self.urls.select(&path.encode_utf16().collect::<Vec<_>>())?;
        self.policies.get(slot as usize)
    }
}
