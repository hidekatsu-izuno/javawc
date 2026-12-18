//! Deployment-only index. Reuse the executable validator's merged signatures
//! so a bridge, an inherited constraint and an XML mapping agree on the target.
use super::*;
use crate::java::classfile::{AnnotationValue, Method, PRIVATE};
use std::collections::HashMap;

#[derive(Default)]
pub(in crate::wasm::bytecode) struct MethodChecks {
    methods: HashMap<String, Vec<(u32, u8)>>,
}

impl MethodChecks {
    pub(in crate::wasm::bytecode) fn is_empty(&self) -> bool {
        self.methods.is_empty()
    }

    pub(in crate::wasm::bytecode) fn collect<R: Read + Seek>(l: &mut Linker<R>) -> Result<Self> {
        let mut out = Self::default();
        for m in plan(l)?.1 {
            if (!m.ctor && m.access & PRIVATE != 0) || m.mapped == Some(false) {
                continue;
            }
            let owner = l.classes.load(&m.owner)?;
            let params = m.cross.constrained() || m.params.iter().any(Part::constrained);
            let mask = u8::from(params) | (u8::from(m.result.constrained()) << 1);
            for args in m.signatures() {
                let mut key = format!("{}(", if m.ctor { "<init>" } else { &m.name });
                for arg in args {
                    key.push_str(arg);
                }
                out.methods.entry(key).or_default().push((owner, mask));
            }
        }
        Ok(out)
    }

    pub(in crate::wasm::bytecode) fn checks<R: Read + Seek>(
        &self,
        class: u32,
        method: &Method,
        annotations: &[RuntimeAnnotation],
        class_annotations: &[RuntimeAnnotation],
        l: &mut Linker<R>,
    ) -> Result<u8> {
        let args = method.descriptor.split_once(')').unwrap().0;
        let Some(entries) = self.methods.get(&format!("{}{args}", method.name)) else {
            return Ok(0);
        };
        let constructor = method.name == "<init>";
        let Some(settings) = l.classes.validation_xml()? else {
            return Ok(0);
        };
        if !settings.enabled {
            return Ok(0);
        }
        let mode = if constructor {
            "CONSTRUCTORS"
        } else if property(&method.name, &method.descriptor).is_some() {
            "GETTER_METHODS"
        } else {
            "NON_GETTER_METHODS"
        };
        let default = settings.types.contains(mode);
        let mut mask = 0;
        for &(owner, checks) in entries {
            let enabled = if owner == class {
                selected(annotations, class_annotations, mode, default)
            } else if !constructor && l.classes.is_assignable(class, owner) {
                // The execution policy of an inherited constraint belongs to
                // its declaration. Keep the implementing class's policy local.
                let Some(file) = l.classes.file(owner) else {
                    continue;
                };
                let attrs = file.runtime_annotations(|d| d == SELECT)?;
                let member = file.methods.iter().find(|candidate| {
                    candidate.name == method.name
                        && candidate
                            .descriptor
                            .split_once(')')
                            .is_some_and(|(params, _)| params == args)
                });
                let member_attrs = if let Some(declaration) = member {
                    file.runtime_member_annotations(
                        &declaration.name,
                        &declaration.descriptor,
                        false,
                    )?
                } else {
                    vec![]
                };
                selected(&member_attrs, &attrs, mode, default)
            } else {
                false
            };
            if enabled {
                mask |= checks;
            }
        }
        Ok(mask)
    }
}

const SELECT: &str = "Ljakarta/validation/executable/ValidateOnExecution;";

fn selected(
    annotations: &[RuntimeAnnotation],
    class_annotations: &[RuntimeAnnotation],
    mode: &str,
    default: bool,
) -> bool {
    for (scope, member) in [(annotations, true), (class_annotations, false)] {
        let Some(a) = scope.iter().find(|a| a.descriptor == SELECT) else {
            continue;
        };
        if let Some(AnnotationValue::Array(types)) = a.elements.get("type") {
            let has = |key: &str| {
                types
                    .iter()
                    .any(|v| matches!(v,AnnotationValue::Enum{name,..} if name==key))
            };
            if !has("IMPLICIT") {
                return has("ALL") || has(mode);
            }
        }
        if member {
            return true;
        }
    }
    default
}
