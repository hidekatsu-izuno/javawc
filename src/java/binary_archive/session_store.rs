//! Link the session adapter only for explicit Servlet deployments.
//! These classes are compiler inputs and are never served as WAR resources.
use super::*;

pub(crate) const LISTENER: &str = "unjw/internal/session/StoreBinding";
pub(crate) const SNAPSHOT: &str = "unjw/internal/session/Snapshot";

fn component(value: &str) -> bool {
    !value.is_empty()
        && value.len() < u16::MAX as usize
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-$".contains(&b))
}

fn parse(option: &str) -> Result<(&str, Option<&str>)> {
    let mut parts = option.split(':');
    let backend = parts.next();
    let namespace = parts.next().unwrap_or_default();
    let bean = parts.next();
    ensure!(
        backend == Some("nosql")
            && component(namespace)
            && bean.is_none_or(component)
            && parts.next().is_none(),
        "expected --session-store nosql:NAMESPACE[:BEAN] with nonempty ASCII identifiers"
    );
    Ok((namespace, bean))
}

impl<R: Read + Seek> BinaryArchive<R> {
    pub(crate) fn add_session_store(&mut self, option: &str) -> Result<()> {
        let (namespace, bean) = parse(option)?;
        ensure!(
            self.target_release() >= 17,
            "Jakarta NoSQL requires Java 17 or newer"
        );
        let (listener, snapshot) =
            crate::java::compiler::emit::session::declarations(namespace, bean)?;
        self.add_generated_classes(
            "unjw-session-bindings.jar",
            BTreeMap::from([(LISTENER.into(), listener), (SNAPSHOT.into(), snapshot)]),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_store_requires_deployment_namespace() {
        assert_eq!(parse("nosql:shop").unwrap(), ("shop", None));
        assert_eq!(parse("nosql:shop:redis").unwrap(), ("shop", Some("redis")));
        for value in [
            "nosql",
            "nosql:",
            "nosql::redis",
            "nosql:shop:",
            "nosql:a:b:c",
            "file:shop",
            "nosql:a/b",
        ] {
            assert!(parse(value).is_err(), "{value}");
        }
    }
}
