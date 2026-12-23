//! Evaluate caller-side expressions before entering the tag file scope.
use super::*;
use crate::java::compiler::emit::jsp::TagFile;

impl Page<'_> {
    pub(in super::super) fn push_tag_file(&mut self, mut tag: Box<TagFile>) -> Result<()> {
        if !self.open.is_empty() || !tag.scripted_attributes(scripted) {
            self.parts.push(Part::TagFile(tag));
            return Ok(());
        }
        let mut context = self.scripts.context;
        context.attributes = ScriptArguments::TagFile;
        let inputs = tag.take_arguments(context.first_argument())?;
        let id = self.scripts.tag_count;
        self.scripts.tag_count += 1;
        self.script(
            "scriptlet",
            &format!(
                "{{ java.lang.Object[] _unjwInputs{id} = new java.lang.Object[{}];",
                inputs.len()
            ),
        )?;
        for (i, (input, descriptor)) in inputs.into_iter().enumerate() {
            let expr = match input {
                ActionValue::Direct(Value::JavaExpression(source)) => {
                    if let Some(descriptor) = descriptor {
                        let ty = setter::parameter_type(&descriptor)?;
                        self.script("scriptlet", &format!("{ty} _unjwArg{id}_{i} = ({source}\n);"))?;
                        format!("_unjwArg{id}_{i}")
                    } else {
                        format!("({source}\n)")
                    }
                }
                ActionValue::Direct(value) => {
                    self.script_value(ScriptValue::Raw(Box::new(value)))?
                }
                ActionValue::Body(parts) => self.named_text(parts)?,
            };
            self.script("scriptlet", &format!("_unjwInputs{id}[{i}] = {expr};"))?;
        }
        let args = format!("{}, _unjwInputs{id}", context.arguments());
        self.emit_action(Part::TagFile(tag), context, args, true)?;
        self.script("scriptlet", "}")
    }
}
