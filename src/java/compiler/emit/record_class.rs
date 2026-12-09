use anyhow::{Result, ensure};

use crate::java::classfile::{FINAL, PRIVATE, PUBLIC, STATIC};

use super::{
    super::syntax::{
        RecordComponent,
        members::{Member as SourceMember, MemberKind, Parameter},
    },
    ClassEmitter,
    annotations::TypeAnnotationTarget,
    classfile::{Code, Member, MemberAnnotations, Pool, RecordField},
};

const OBJECT_METHODS_BOOTSTRAP: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/TypeDescriptor;Ljava/lang/Class;Ljava/lang/String;[Ljava/lang/invoke/MethodHandle;)Ljava/lang/Object;";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RecordConstructor {
    Delegating,
    Explicit,
    Compact,
    Implicit,
}

impl RecordConstructor {
    pub(super) fn assigns_components(self) -> bool {
        matches!(self, Self::Compact | Self::Implicit)
    }
}

pub(super) struct RecordLayout {
    pub(super) components: Vec<RecordField>,
    pub(super) parameters: Vec<Parameter>,
    pub(super) canonical: String,
}

impl RecordLayout {
    pub(super) fn apply_constructor_annotations(
        &self,
        output: &mut MemberAnnotations,
    ) -> Result<()> {
        for (index, component) in self.components.iter().enumerate() {
            output
                .parameters
                .push(component.annotations.parameter.clone());
            output.type_uses.append_at(
                &component.annotations.ty,
                TypeAnnotationTarget::Parameter(u8::try_from(index)?),
            );
        }
        Ok(())
    }
}

impl ClassEmitter<'_, '_> {
    pub(super) fn record_layout(
        &self,
        components: &[RecordComponent],
        members: &[SourceMember],
    ) -> Result<RecordLayout> {
        let mut fields = Vec::with_capacity(components.len());
        let mut parameters = Vec::with_capacity(components.len());
        for component in components {
            let name = &component.name.text;
            ensure!(
                !matches!(
                    name.as_str(),
                    "clone"
                        | "finalize"
                        | "getClass"
                        | "hashCode"
                        | "notify"
                        | "notifyAll"
                        | "toString"
                        | "wait"
                ),
                "illegal record component name {name}"
            );
            let dimensions = usize::from(component.varargs.is_some());
            let scope = super::TypeScope::default();
            let signature = self.signature_type(&component.ty, dimensions, scope)?;
            let descriptor = self.erased_in_scope(&component.ty, dimensions, scope)?;
            let implicit_accessor = !members.iter().any(|member| {
                matches!(&member.kind, MemberKind::Method(method)
                    if method.name.text == *name && method.parameters.formals.is_empty())
            });
            fields.push(RecordField {
                name: name.clone(),
                descriptor,
                signature: signature.map(|ty| ty.signature()),
                annotations: self.record_component_annotations(component, implicit_accessor)?,
            });
            parameters.push(Parameter {
                modifiers: Vec::new(),
                ty: component.ty.clone(),
                name: component.name.clone(),
                dimensions: Vec::new(),
                varargs: component.varargs.clone(),
                span: component.span,
            });
        }
        let canonical = self.method_descriptor(&parameters, "V", Default::default())?;
        Ok(RecordLayout {
            components: fields,
            parameters,
            canonical,
        })
    }

    pub(super) fn record_members(
        &self,
        record: &RecordLayout,
        pool: &mut Pool,
        methods: &mut Vec<Member>,
    ) -> Result<()> {
        let mut getters = Vec::with_capacity(record.components.len());
        for component in &record.components {
            let field = pool.member(9, &self.name, &component.name, &component.descriptor)?;
            getters.push(pool.handle(1, field)?); // REF_getField
            let descriptor = format!("(){}", component.descriptor);
            if let Some(method) = methods
                .iter()
                .find(|method| method.name == component.name && method.descriptor.starts_with("()"))
            {
                ensure!(
                    method.access & (PUBLIC | STATIC) == PUBLIC && method.descriptor == descriptor,
                    "record accessor {} must be public with result {}",
                    component.name,
                    component.descriptor
                );
                continue;
            }
            let width = super::body::slots(&component.descriptor);
            let mut code = Code::default();
            code.op(&[0x2a], 0, 1)?;
            code.indexed(0xb4, field, 1, width)?;
            code.op(
                &[0xac + super::body::type_offset(&component.descriptor)],
                width,
                0,
            )?;
            let mut annotations = MemberAnnotations {
                declaration: component.annotations.accessor.clone(),
                ..MemberAnnotations::default()
            };
            annotations
                .type_uses
                .append_at(&component.annotations.ty, TypeAnnotationTarget::Return);
            methods.push(Member {
                annotations,
                exceptions: Vec::new(),
                signature: component.signature.as_ref().map(|ty| format!("(){ty}")),
                access: PUBLIC,
                name: component.name.clone(),
                descriptor,
                body: Some(code.body(1, Vec::new(), Vec::new())?),
                parameters: Vec::new(),
            });
        }

        let mut bootstrap = None;
        for (name, arguments, result) in [
            ("equals", "Ljava/lang/Object;", "Z"),
            ("hashCode", "", "I"),
            ("toString", "", "Ljava/lang/String;"),
        ] {
            let descriptor = format!("({arguments}){result}");
            if let Some(method) = methods.iter().find(|method| {
                method.name == name
                    && method
                        .descriptor
                        .split_once(')')
                        .is_some_and(|(params, _)| params.strip_prefix('(') == Some(arguments))
            }) {
                ensure!(
                    method.access & (PUBLIC | STATIC) == PUBLIC && method.descriptor == descriptor,
                    "record method {name} must be public with result {result}"
                );
                continue;
            }
            let index = match bootstrap {
                Some(index) => index,
                None => {
                    let index = self.record_bootstrap(record, pool, &getters)?;
                    bootstrap = Some(index);
                    index
                }
            };
            let mut code = Code::default();
            code.op(&[0x2a], 0, 1)?;
            let locals = if arguments.is_empty() {
                1
            } else {
                code.op(&[0x2b], 0, 1)?;
                2
            };
            let call_descriptor = format!("(L{};{arguments}){result}", self.name);
            let [high, low] = pool
                .dynamic_call(index, name, &call_descriptor)?
                .to_be_bytes();
            code.op(&[0xba, high, low, 0, 0], locals, 1)?;
            code.op(&[0xac + super::body::type_offset(result)], 1, 0)?;
            methods.push(Member {
                annotations: Default::default(),
                exceptions: Vec::new(),
                signature: None,
                access: PUBLIC | FINAL,
                name: name.into(),
                descriptor,
                body: Some(code.body(locals, Vec::new(), Vec::new())?),
                parameters: if arguments.is_empty() {
                    Vec::new()
                } else {
                    vec![(Some("o".into()), 0)]
                },
            });
        }
        Ok(())
    }

    fn record_bootstrap(
        &self,
        record: &RecordLayout,
        pool: &mut Pool,
        getters: &[u16],
    ) -> Result<u16> {
        let method = pool.member(
            10,
            "java/lang/runtime/ObjectMethods",
            "bootstrap",
            OBJECT_METHODS_BOOTSTRAP,
        )?;
        let handle = pool.handle(6, method)?; // REF_invokeStatic
        let names = record
            .components
            .iter()
            .map(|component| component.name.as_str())
            .collect::<Vec<_>>()
            .join(";");
        let names = pool.string(&names.encode_utf16().collect::<Vec<_>>())?;
        let mut arguments = vec![pool.class(&self.name)?, names];
        arguments.extend_from_slice(getters);
        pool.bootstrap(handle, arguments)
    }
}

pub(super) fn component_member(component: &RecordField) -> Member {
    Member {
        annotations: MemberAnnotations {
            declaration: component.annotations.field.clone(),
            type_uses: component.annotations.ty.clone(),
            ..MemberAnnotations::default()
        },
        exceptions: Vec::new(),
        signature: component.signature.clone(),
        access: PRIVATE | FINAL,
        name: component.name.clone(),
        descriptor: component.descriptor.clone(),
        body: None,
        parameters: Vec::new(),
    }
}
