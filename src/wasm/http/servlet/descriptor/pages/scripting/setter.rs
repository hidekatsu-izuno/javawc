//! A Java expression is a method argument, not text for EL coercion.
use super::*;
use crate::java::compiler::emit::jsp::Beans;
use crate::wasm::http::servlet::java_identifier;

impl Page<'_> {
    pub(in super::super) fn script_setter(
        &mut self,
        id: &str,
        key: String,
        expression: String,
    ) -> Result<()> {
        let owner = self
            .bean_types
            .get(id)
            .context("Java jsp:setProperty requires jsp:useBean")?;
        let setters = &mut self.scripts.setters;
        let next = setters.len();
        let method = *setters.entry((owner.clone(), key)).or_insert(next);
        // Capture the receiver before evaluating the expression, even when
        // the expression replaces the scoped attribute.
        let name = java_string(id);
        self.script(
            "scriptlet",
            &format!("_unjwSet{method}(pageContext.findAttribute({name}), ({expression}\n));"),
        )
    }
}

impl Scripts {
    pub(in super::super) fn resolve_setters(
        &mut self,
        beans: &mut Option<Beans>,
        scan: impl FnOnce() -> Result<Beans>,
    ) -> Result<()> {
        if self.setters.is_empty() {
            return Ok(());
        }
        let beans = match beans {
            Some(b) => b,
            None => beans.insert(scan()?),
        };
        for ((owner, key), index) in &self.setters {
            let (setter, descriptor) = beans.setter(owner, key)?;
            ensure!(java_identifier(setter), "invalid JSP setter name");
            let owner = owner.replace('/', ".");
            let ty = parameter_type(descriptor)?;
            self.declarations.push_str(&format!(
                "private void _unjwSet{index}(java.lang.Object bean, {ty} value) throws java.lang.Throwable {{ (({owner})bean).{setter}(value); }}\n"
            ));
        }
        Ok(())
    }
}

pub(super) fn parameter_type(descriptor: &str) -> Result<String> {
    let element = descriptor.trim_start_matches('[');
    let ty = match element {
        "Z" => "boolean",
        "B" => "byte",
        "C" => "char",
        "S" => "short",
        "I" => "int",
        "J" => "long",
        "F" => "float",
        "D" => "double",
        _ => {
            let name = element
                .strip_prefix('L')
                .and_then(|n| n.strip_suffix(';'))
                .context("invalid JSP setter type")?;
            ensure!(
                name.split('/').all(java_identifier),
                "invalid JSP setter type"
            );
            name
        }
    };
    Ok(ty.replace('/', ".") + &"[]".repeat(descriptor.len() - element.len()))
}
