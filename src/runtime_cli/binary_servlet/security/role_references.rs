//! Resolve the role references of the servlet handling an authenticated request.

use std::collections::HashMap;

use javawc::wasm::archive_runtime::ServletRoleReferences;

use super::basic::Identity;

#[derive(Default)]
pub(super) struct RoleReferences {
    by_servlet: HashMap<i32, HashMap<String, String>>,
    declared_double_star: bool,
}

impl RoleReferences {
    pub(super) fn new(settings: ServletRoleReferences, legacy_declared_double_star: bool) -> Self {
        Self {
            by_servlet: settings
                .links
                .into_iter()
                .map(|(slot, roles)| (slot, roles.into_iter().collect()))
                .collect(),
            declared_double_star: settings.declared_double_star || legacy_declared_double_star,
        }
    }

    pub(super) fn declare_role(&mut self, role: &str) {
        self.declared_double_star |= role == "**";
    }

    pub(super) fn configured(&self) -> bool {
        !self.by_servlet.is_empty() || self.declared_double_star
    }

    pub(super) fn permits(&self, servlet: i32, name: &str, identity: &Identity) -> bool {
        if name == "*" {
            return false;
        }
        if name == "**" && !self.declared_double_star {
            return true;
        }
        let resolved = self
            .by_servlet
            .get(&servlet)
            .and_then(|roles| roles.get(name))
            .map_or(name, String::as_str);
        identity.has_role(resolved)
    }
}
