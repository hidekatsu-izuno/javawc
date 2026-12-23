//! Evaluate request-time Java attributes in the enclosing script block.
//! Pass their values to the existing dispatch emitter without writing to
//! observable page or request attributes.
use super::*;

pub(super) fn scripted(page: &ActionValue, params: &[(String, ActionValue)]) -> bool {
    std::iter::once(page)
        .chain(params.iter().map(|(_, v)| v))
        .any(|v| match v {
            ActionValue::Direct(v) => matches!(v, Value::JavaExpression(_)),
            ActionValue::Body(parts) => parts.iter().any(super::scripted),
        })
}

impl Page<'_> {
    pub(in super::super) fn request_value(&self, text: &str, xml: bool) -> Result<Value> {
        let (start, end) = if xml { ("%=", "%") } else { ("<%=", "%>") };
        if let Some(source) = text.strip_prefix(start).and_then(|s| s.strip_suffix(end)) {
            ensure!(
                !self.scripts.disabled && self.tag_file.is_none(),
                "JSP scripting disabled"
            );
            ensure!(!source.trim().is_empty(), "empty JSP attribute expression");
            return Ok(Value::JavaExpression(source.replace("%\\>", "%>")));
        }
        self.attribute(text)
    }

    pub(in super::super) fn push_dispatch(&mut self, mut part: Part) -> Result<()> {
        let Part::Dispatch {
            page,
            params,
            forward,
            ..
        } = &mut part
        else {
            unreachable!();
        };
        if !scripted(page, params) || !self.open.is_empty() {
            self.parts.push(part);
            return Ok(());
        }
        self.script("scriptlet", "")?;
        let control = *forward;
        let mut context = self.scripts.context;
        // Slot zero is this, followed by the seven fixed callback arguments.
        let first = context.first_argument();
        let count = std::iter::once(&*page)
            .chain(params.iter().map(|(_, value)| value))
            .filter(|v| !matches!(v, ActionValue::Direct(Value::Literal(_))))
            .count();
        let mut args = context.arguments();
        context.attributes = if count <= usize::from(255 - first) {
            ScriptArguments::Direct(count as u16)
        } else {
            args.push_str(", new java.lang.String[] {");
            ScriptArguments::Array
        };
        let mut index = 0u16;
        // Evaluate named bodies before the direct Java and EL arguments.
        // Keep each result local even if the attribute is referenced again.
        for (i, value) in std::iter::once(page)
            .chain(params.iter_mut().map(|(_, v)| v))
            .enumerate()
        {
            if matches!(value, ActionValue::Direct(Value::Literal(_))) {
                continue;
            }
            let argument = if context.attributes == ScriptArguments::Array {
                Value::SavedElement(first, index)
            } else {
                Value::Saved(first + index)
            };
            let original = std::mem::replace(value, ActionValue::Direct(argument));
            let expression = match original {
                ActionValue::Direct(Value::JavaExpression(source)) if i == 0 => {
                    format!("({source}\n)")
                }
                ActionValue::Direct(Value::JavaExpression(source)) => {
                    format!("java.lang.String.valueOf({source}\n)")
                }
                ActionValue::Body(body) => {
                    let text = self.named_text(body)?;
                    let id = self.scripts.tag_count;
                    self.scripts.tag_count += 1;
                    self.script("scriptlet", &format!("String _unjwNamed{id} = {text};"))?;
                    format!("_unjwNamed{id}")
                }
                attr => self.script_value(ScriptValue::Attribute(Box::new(attr)))?,
            };
            if index != 0 || context.attributes != ScriptArguments::Array {
                args.push_str(", ");
            }
            args.push_str(&expression);
            index = index
                .checked_add(1)
                .context("JSP dispatch method too large")?;
        }
        if context.attributes == ScriptArguments::Array {
            args.push('}');
        }
        self.emit_action(part, context, args, control)
    }

    pub(in super::super) fn push_setter_body(
        &mut self,
        id: String,
        key: String,
        body: Vec<Part>,
    ) -> Result<()> {
        if !self.open.is_empty() || !body.iter().any(super::scripted) {
            self.parts.push(Part::SetPropertyBody(id, key, body));
            return Ok(());
        }
        let value = self.named_text(body)?;
        let mut context = self.scripts.context;
        context.attributes = ScriptArguments::Direct(1);
        let slot = context.first_argument();
        let args = format!("{}, {value}", context.arguments());
        self.emit_action(
            Part::SetProperty(id, key, Value::Saved(slot)),
            context,
            args,
            false,
        )
    }

    pub(super) fn emit_action(
        &mut self,
        part: Part,
        context: ContextArgs,
        args: String,
        control: bool,
    ) -> Result<()> {
        let Some(Part::Script(id, _, fragments)) = self.parts.last_mut() else {
            anyhow::bail!("missing JSP action script context")
        };
        let index = self.scripts.fragments.len();
        self.scripts
            .fragments
            .push((control.then(|| "boolean".into()), context));
        fragments.push(ScriptFragment {
            id: index,
            parent: context.parent.is_some(),
            xml: context.xml.is_some(),
            arguments: context.attributes,
            parts: vec![part],
            control,
            value: None,
        });
        let call = format!(
            "_unjwRender{index}(request, response, out, _unjwScope, _unjwProperties, pageContext, _unjwInvocation{args})"
        );
        let block = &mut self.scripts.blocks[*id];
        if control {
            block.push_str(&format!(
                "if ({call}) {{ _unjwStopped[0] = true; return; }}\n"
            ));
        } else {
            block.push_str(&format!("{call};\n"));
        }
        Ok(())
    }
}
