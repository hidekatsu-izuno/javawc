//! Report the method sets that a Servlet URL policy does not cover.

use javawc::wasm::archive_runtime::{ServletDescriptorSecurity, ServletSecurityPolicy};

pub(super) enum Uncovered<'a> {
    Except(Vec<&'a str>),
    Listed(Vec<&'a str>),
}

impl<'a> Uncovered<'a> {
    pub(super) fn for_annotation(policy: &'a ServletSecurityPolicy) -> Self {
        Self::Except(
            policy
                .methods
                .iter()
                .map(|(name, _)| name.as_str())
                .collect(),
        )
    }

    pub(super) fn for_descriptor(policy: &'a ServletDescriptorSecurity) -> Option<Self> {
        if policy.default_access.is_none() {
            let covered = policy
                .methods
                .iter()
                .filter_map(|(name, access)| access.is_some().then_some(name.as_str()))
                .collect();
            Some(Self::Except(covered))
        } else {
            let uncovered: Vec<_> = policy
                .methods
                .iter()
                .filter_map(|(name, access)| access.is_none().then_some(name.as_str()))
                .collect();
            (!uncovered.is_empty()).then_some(Self::Listed(uncovered))
        }
    }

    pub(super) fn report(self, pattern: &str, denied: bool) {
        let methods = match self {
            Self::Except(covered) if covered.is_empty() => "all methods".to_owned(),
            Self::Except(covered) => format!("all methods except {}", covered.join(", ")),
            Self::Listed(methods) => methods.join(", "),
        };
        let outcome = if denied { " (denied by web.xml)" } else { "" };
        eprintln!("Servlet security URL pattern {pattern:?} leaves {methods} uncovered{outcome}");
    }
}

pub(super) fn annotation_leaves_default_uncovered(policy: &ServletSecurityPolicy) -> bool {
    // Servlet 6.1 §13.4.1.2 omits the method-independent constraint only
    // when its values are default and at least one method is non-default.
    policy.default_access.is_unrestricted()
        && policy
            .methods
            .iter()
            .any(|(_, access)| !access.is_unrestricted())
}
