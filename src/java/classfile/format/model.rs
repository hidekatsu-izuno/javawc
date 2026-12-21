//! Semantic diagnostics for java.lang.classfile, separate from VM definition checks.
use std::collections::HashSet;

use super::{MemberChecks, field_slots, method_slots, unqualified};
use crate::java::classfile::{
    ABSTRACT, BRIDGE, ClassFile, Constant, FINAL, INTERFACE, ModelAttribute, ModelAttributes,
    NATIVE, STATIC,
};
use anyhow::{Result, ensure};

fn method_name(name: &str) -> bool {
    matches!(name, "<init>" | "<clinit>") || (unqualified(name) && !name.contains(['<', '>']))
}

fn field_type(mut desc: &str) -> bool {
    matches!(field_slots(&mut desc, None), Ok(Some(_))) && desc.is_empty()
}

fn class_name(name: &str) -> bool {
    if name.starts_with('[') {
        field_type(name)
    } else {
        name.split('/').all(unqualified)
    }
}

fn descriptor(desc: &str, method: bool) -> bool {
    if method {
        matches!(method_slots(desc, false, None), Ok(Some(_)))
    } else {
        field_type(desc)
    }
}

fn report_attributes(table: &[ModelAttribute], owner: &str, errors: &mut Vec<String>) {
    for attr in table {
        if attr.status.duplicate {
            errors.push(format!("Multiple {} attributes in {owner}", attr.name));
        }
        if attr.status.wrong_length {
            errors.push(format!("Wrong {} attribute length in {owner}", attr.name));
        }
    }
}

impl ClassFile {
    pub(crate) fn model_errors(&self, attributes: &ModelAttributes) -> Vec<String> {
        let mut errors = Vec::new();
        let class = &self.name;
        for (index, constant) in self.pool.entries.iter().enumerate() {
            if let Err(e) = self.check_model_constant(index as u16, constant, &mut errors) {
                errors.push(format!("{e} at constant pool index {index} in {class}"));
            }
        }
        let mut interfaces = HashSet::new();
        for interface in &self.interfaces {
            if !interfaces.insert(interface) {
                errors.push(format!("Duplicate interface {interface} in {class}"));
            }
        }
        let mut members = HashSet::new();
        for f in &self.fields {
            if !members.insert((&f.name, &f.descriptor)) {
                errors.push(format!(
                    "Duplicate field name {} with signature {} in {class}",
                    f.name, f.descriptor
                ));
            }
            if !unqualified(&f.name) {
                errors.push(format!("Illegal field name {} in {class}", f.name));
            }
        }
        members.clear();
        for m in &self.methods {
            if !members.insert((&m.name, &m.descriptor)) {
                errors.push(format!(
                    "Duplicate method name {} with signature {} in {class}",
                    m.name, m.descriptor
                ));
            }
            if m.name == "<clinit>" && m.access & STATIC == 0 {
                errors.push(format!("Method <clinit> is not static in {class}"));
            }
            if m.name == "<init>" && self.access & INTERFACE != 0 {
                errors.push(format!(
                    "Interface cannot have a method named <init> in {class}"
                ));
            }
            if !method_name(&m.name) {
                errors.push(format!("Illegal method name {} in {class}", m.name));
            }
        }
        report_attributes(&attributes.class, class, &mut errors);
        for attr in &attributes.class {
            match attr.name.as_str() {
                "InnerClasses" if !attr.status.duplicate => {
                    for inner in &attributes.inner_classes {
                        if inner.outer.as_ref() == Some(&inner.inner) {
                            errors.push(format!("Class is both outer and inner class in {class}"));
                        }
                    }
                }
                "NestMembers" if self.nest_host.is_some() => {
                    errors.push(format!(
                        "Conflicting NestHost and NestMembers attributes in {class}"
                    ));
                }
                "PermittedSubclasses" if self.access & FINAL != 0 => {
                    errors.push(format!(
                        "PermittedSubclasses attribute in final class {class}"
                    ));
                }
                _ => {}
            }
        }
        if let Some(components) = &self.record {
            for (component, table) in components.iter().zip(&attributes.components) {
                report_attributes(table, &component.name, &mut errors);
            }
        }
        let checks = MemberChecks {
            class,
            interface: self.access & INTERFACE != 0,
            major: self.version.major,
            java8: false,
        };
        for (f, table) in self.fields.iter().zip(&attributes.fields) {
            report_attributes(table, &f.name, &mut errors);
            for attr in table.iter().filter(|attr| attr.name == "ConstantValue") {
                if let Some(index) = attr.first
                    && checks.constant(&self.pool, index, &f.descriptor).is_err()
                {
                    errors.push(format!("Bad constant value type in {class}.{}", f.name));
                }
            }
        }
        for (i, m) in self.methods.iter().enumerate() {
            report_attributes(&attributes.methods[i], &m.name, &mut errors);
            report_attributes(&attributes.code[i].attributes, &m.name, &mut errors);
            if m.code.is_none() {
                if m.access & (ABSTRACT | NATIVE | BRIDGE) == 0 && self.version.major >= 51 {
                    errors.push(format!("Missing Code attribute in {class}.{}", m.name));
                }
                continue;
            }
            let slots = method_slots(&m.descriptor, false, None).ok().flatten();
            for max_locals in attributes.methods[i]
                .iter()
                .filter_map(|attr| attr.max_locals)
            {
                if m.access & (NATIVE | ABSTRACT) != 0 {
                    errors.push(format!(
                        "Code attribute in native or abstract method {class}.{}",
                        m.name
                    ));
                }
                if let Some(slots) = slots
                    && slots + usize::from(m.access & STATIC == 0) > usize::from(max_locals)
                {
                    errors.push(format!(
                        "Arguments can't fit into locals in {class}.{}",
                        m.name
                    ));
                }
            }
        }
        errors
    }

    // Inspect unused references too. Never follow a bootstrap argument recursively,
    // since constant-dynamic entries can form cycles.
    fn check_model_constant(
        &self,
        index: u16,
        constant: &Constant,
        errors: &mut Vec<String>,
    ) -> Result<()> {
        use Constant::*;
        match *constant {
            Class(i) => ensure!(class_name(&self.pool.text_ref(i)?), "Invalid class name"),
            FieldRef(..) | MethodRef(..) | InterfaceMethodRef(..) => {
                let method = !matches!(constant, FieldRef(..));
                let member = if method {
                    self.method_ref(index)?.0
                } else {
                    self.field_ref(index)?
                };
                if !class_name(&member.class) {
                    errors.push(format!(
                        "Invalid owner at constant pool index {index} in {}",
                        self.name
                    ));
                }
                if !descriptor(&member.descriptor, method) {
                    errors.push(format!(
                        "Invalid descriptor at constant pool index {index} in {}",
                        self.name
                    ));
                }
                if method {
                    ensure!(
                        method_name(&member.name),
                        "Illegal method name {}",
                        member.name
                    );
                } else {
                    ensure!(
                        unqualified(&member.name),
                        "Illegal field name {}",
                        member.name
                    );
                }
            }
            MethodType(i) => ensure!(
                descriptor(&self.pool.text_ref(i)?, true),
                "Invalid method type"
            ),
            MethodHandle(..) => {
                let handle = self.method_handle(index)?;
                ensure!(
                    class_name(&handle.target.class)
                        && descriptor(&handle.target.descriptor, handle.kind > 4),
                    "Invalid method handle"
                );
            }
            Dynamic(..) | InvokeDynamic(..) => {
                let method = matches!(constant, InvokeDynamic(..));
                let site = if method {
                    self.dynamic_call(index)?
                } else {
                    self.dynamic_constant(index)?.unwrap()
                };
                ensure!(
                    unqualified(&site.name) && descriptor(&site.descriptor, method),
                    "Invalid dynamic descriptor"
                );
            }
            NameAndType(name, ty) => {
                self.pool.text_ref(name)?;
                self.pool.text_ref(ty)?;
            }
            Module(i) | Package(i) => {
                self.pool.text_ref(i)?;
            }
            String(i) => ensure!(
                matches!(self.pool.entry(i)?, AsciiText(_) | Utf16Text(_)),
                "Invalid string constant"
            ),
            Reserved | AsciiText(_) | Utf16Text(_) | Number(_) => {}
        }
        Ok(())
    }
}
