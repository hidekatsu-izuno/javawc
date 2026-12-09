use super::{InvocationConversion, Resolver, descriptor::split_type};

#[derive(Clone, Copy)]
pub(in crate::java::compiler::resolve) struct JvmType<'a> {
    pub descriptor: &'a str,
    pub module: &'a str,
}

impl<'a> JvmType<'a> {
    pub(super) fn component(self) -> Option<Self> {
        Some(Self {
            descriptor: self.descriptor.strip_prefix('[')?,
            module: self.module,
        })
    }

    fn reference(self) -> bool {
        self.descriptor.starts_with(['L', '['])
    }
}

pub(in crate::java::compiler) const WRAPPERS: &[(&str, &str, &str)] = &[
    ("Z", "Ljava/lang/Boolean;", "booleanValue"),
    ("B", "Ljava/lang/Byte;", "byteValue"),
    ("C", "Ljava/lang/Character;", "charValue"),
    ("S", "Ljava/lang/Short;", "shortValue"),
    ("I", "Ljava/lang/Integer;", "intValue"),
    ("J", "Ljava/lang/Long;", "longValue"),
    ("F", "Ljava/lang/Float;", "floatValue"),
    ("D", "Ljava/lang/Double;", "doubleValue"),
];

impl Resolver<'_, '_> {
    pub(in crate::java::compiler) fn assignment_conversion(
        &self,
        source: usize,
        actual: &str,
        formal: &str,
    ) -> Option<InvocationConversion> {
        let module = self.source_module(source);
        self.invocation_conversion(
            JvmType {
                descriptor: actual,
                module,
            },
            JvmType {
                descriptor: formal,
                module,
            },
            true,
        )
    }

    pub(super) fn invocation_conversion(
        &self,
        actual: JvmType<'_>,
        formal: JvmType<'_>,
        loose: bool,
    ) -> Option<InvocationConversion> {
        use InvocationConversion::*;
        if self.same_invocation_type(actual, formal) {
            return Some(Identity);
        }
        if widens_primitive(actual.descriptor, formal.descriptor) {
            return Some(WidenPrimitive);
        }
        if self.widens_reference(actual, formal) {
            return Some(WidenReference);
        }
        if !loose {
            return None;
        }
        if let Some(&(_, wrapper, _)) = WRAPPERS
            .iter()
            .find(|&&(primitive, _, _)| actual.descriptor == primitive)
        {
            let boxed = JvmType {
                descriptor: wrapper,
                module: actual.module,
            };
            if self.same_invocation_type(boxed, formal) {
                return Some(Box);
            }
            if self.widens_reference(boxed, formal) {
                return Some(BoxAndWidenReference);
            }
        }
        if let Some(&(primitive, _, _)) = WRAPPERS
            .iter()
            .find(|&&(_, wrapper, _)| actual.descriptor == wrapper)
        {
            if primitive == formal.descriptor {
                return Some(Unbox);
            }
            if widens_primitive(primitive, formal.descriptor) {
                return Some(UnboxAndWidenPrimitive);
            }
        }
        None
    }

    pub(super) fn same_invocation_type(&self, actual: JvmType<'_>, formal: JvmType<'_>) -> bool {
        if actual.descriptor != formal.descriptor {
            return false;
        }
        let component = actual.descriptor.trim_start_matches('[');
        let Some(name) = class_name(component) else {
            return true;
        };
        match (
            self.binary_parent(actual.module, &name),
            self.binary_parent(formal.module, &name),
        ) {
            (Some(actual), Some(formal)) => actual == formal,
            _ => actual.module == formal.module || name.starts_with("java."),
        }
    }

    fn widens_reference(&self, actual: JvmType<'_>, formal: JvmType<'_>) -> bool {
        if !formal.reference() {
            return false;
        }
        if actual.descriptor.is_empty() {
            return true;
        }
        if !actual.reference() {
            return false;
        }
        if formal.descriptor == "Ljava/lang/Object;" {
            return true;
        }
        if let Some(actual_component) = actual.component() {
            if matches!(
                formal.descriptor,
                "Ljava/lang/Cloneable;" | "Ljava/io/Serializable;"
            ) {
                return true;
            }
            return formal.component().is_some_and(|formal_component| {
                self.same_invocation_type(actual_component, formal_component)
                    || self.widens_reference(actual_component, formal_component)
            });
        }
        let Some(actual) =
            class_name(actual.descriptor).and_then(|name| self.binary_parent(actual.module, &name))
        else {
            return false;
        };
        let Some(formal) =
            class_name(formal.descriptor).and_then(|name| self.binary_parent(formal.module, &name))
        else {
            return false;
        };
        self.is_subclass(actual, formal)
    }
}

pub(in crate::java::compiler) fn method_signature(descriptor: &str) -> Option<(Vec<&str>, &str)> {
    let mut remaining = descriptor.strip_prefix('(')?;
    let mut parameters = Vec::new();
    loop {
        if let Some(result) = remaining.strip_prefix(')') {
            if result == "V" || split_type(result).is_some_and(|(_, rest)| rest.is_empty()) {
                return Some((parameters, result));
            }
            return None;
        }
        let (parameter, rest) = split_type(remaining)?;
        parameters.push(parameter);
        remaining = rest;
    }
}

fn class_name(descriptor: &str) -> Option<String> {
    Some(
        descriptor
            .strip_prefix('L')?
            .strip_suffix(';')?
            .replace('/', "."),
    )
}

fn widens_primitive(actual: &str, formal: &str) -> bool {
    match actual {
        "B" => matches!(formal, "S" | "I" | "J" | "F" | "D"),
        "C" | "S" => matches!(formal, "I" | "J" | "F" | "D"),
        "I" => matches!(formal, "J" | "F" | "D"),
        "J" => matches!(formal, "F" | "D"),
        "F" => formal == "D",
        _ => false,
    }
}
