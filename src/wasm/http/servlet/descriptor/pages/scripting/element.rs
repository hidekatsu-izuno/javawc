//! Compile Java expressions in jsp:element in the surrounding lexical scope.
use super::*;
use crate::java::compiler::emit::jsp::Element;

pub(super) fn needs_script(element: &Element) -> bool {
    let java = |value: &Value| matches!(value, Value::JavaExpression(_));
    java(&element.name)
        || element.attrs.iter().any(|attr| {
            attr.value.as_ref().is_some_and(java)
                || attr.omit.as_ref().is_some_and(java)
                || attr.body.iter().any(scripted)
        })
        || element.body.iter().flatten().any(scripted)
}

impl Page<'_> {
    pub(in super::super) fn push_element_body(&mut self, body: Vec<Part>) -> Result<()> {
        if self.open.is_empty() && body.iter().any(scripted) {
            self.script_parts(body)
        } else {
            self.parts.extend(body);
            Ok(())
        }
    }

    fn element_value(&mut self, value: Value) -> Result<String> {
        match value {
            Value::JavaExpression(source) => Ok(format!("({source}\n)")),
            Value::Literal(text) => Ok(java_string(&text)),
            value => self.script_value(ScriptValue::Raw(Box::new(value))),
        }
    }

    pub(in super::super) fn push_element(&mut self, element: Box<Element>) -> Result<()> {
        if !needs_script(&element) || !self.open.is_empty() {
            self.parts.push(Part::Element(element));
            return Ok(());
        }
        let order = element.attribute_order();
        let Element {
            name,
            mut attrs,
            body,
        } = *element;
        self.script("scriptlet", "{")?;
        // Evaluate named bodies in source order even when omit later hides
        // their values. The direct expressions follow the output order.
        for (i, attr) in attrs.iter_mut().enumerate() {
            if attr.value.is_none() {
                let value = self.named_text(std::mem::take(&mut attr.body))?;
                self.script("scriptlet", &format!("String _unjwAttr{i} = {value};"))?;
            }
        }
        let name = self.element_value(name)?;
        self.script(
            "scriptlet",
            &format!(
                "java.lang.StringBuilder _unjwStart = new java.lang.StringBuilder(\"<\" + {name});"
            ),
        )?;
        for i in order {
            let attr = &mut attrs[i];
            let test = match attr.omit.take() {
                Some(Value::JavaExpression(source)) => Some(format!(
                    "java.lang.Boolean.valueOf({source}\n).booleanValue()"
                )),
                Some(value) => Some(self.script_value(ScriptValue::Test(Box::new(value)))?),
                None => None,
            };
            let value = match attr.value.take() {
                Some(value) => self.element_value(value)?,
                None => format!("_unjwAttr{i}"),
            };
            let prefix = java_string(&format!(" {}=\"", attr.name));
            let guard = test.map(|t| format!("if (!({t})) ")).unwrap_or_default();
            self.script(
                "scriptlet",
                &format!("{guard}_unjwStart.append({prefix} + {value} + \"\\\"\");"),
            )?;
        }
        // Write only after the entire start tag has succeeded.
        let end = if body.is_some() { ">" } else { "/>" };
        self.script(
            "scriptlet",
            &format!("out.write(_unjwStart.append(\"{end}\").toString()); }}"),
        )?;
        if let Some(body) = body {
            self.script_parts(body)?;
            self.script(
                "scriptlet",
                &format!("out.write(\"</\" + {name} + \">\" );"),
            )?;
        }
        Ok(())
    }
}
