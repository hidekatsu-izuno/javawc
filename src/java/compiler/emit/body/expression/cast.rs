use anyhow::{Context, Result, ensure};

use crate::java::compiler::{signature, syntax::Type};

use super::{
    BodyEmitter, BodySyntax, ExprId, ExprKind, GenericType, InvocationConversion,
    InvocationTypeArgument, TypeAnnotationTarget, TypeAnnotations, Value, numeric_cast,
};

impl BodyEmitter<'_, '_, '_> {
    pub(super) fn cast_expression(
        &mut self,
        get: &dyn BodySyntax,
        ty: &Type,
        bounds: &[Type],
        operand: ExprId,
        context: Option<&InvocationTypeArgument>,
    ) -> Result<Value> {
        if !bounds.is_empty() {
            return self.intersection_cast(get, ty, bounds, operand, context);
        }
        let (target, ty_signature) = self.annotated_type(ty, 0)?;
        let annotations = self.expression_type_annotations(
            ty,
            TypeAnnotationTarget::Cast {
                offset: 0,
                index: 0,
            },
        )?;
        let mut value = if is_function_operand(get, operand) {
            let ty = ty_signature
                .clone()
                .or_else(|| signature::field(&target))
                .context("invalid functional expression cast target")?;
            self.targeted_expression(
                get,
                operand,
                Some(&InvocationTypeArgument {
                    ty,
                    erasure: target.clone(),
                }),
            )?
        } else {
            self.expression(get, operand)?
        };
        let mut offset = value.code.position();
        if target.starts_with(['L', '[']) {
            self.check_reference_cast(&value, &target)?;
            if !matches!(
                self.class.resolver.assignment_conversion(
                    self.class.source,
                    &value.descriptor,
                    &target,
                ),
                Some(InvocationConversion::Identity | InvocationConversion::WidenReference)
            ) {
                let class = self.pattern_class_index(&target)?;
                value.code.indexed(0xc0, class, 1, 1)?;
            }
            value.descriptor = target;
            value.generic_type = ty_signature;
        } else if !(target == "Z" && value.descriptor == "Z") {
            numeric_cast(&mut value, &target)?;
            offset = value.code.position();
        }
        value.code.add_type_annotations(annotations, offset);
        Ok(value)
    }

    fn intersection_cast(
        &mut self,
        get: &dyn BodySyntax,
        first: &Type,
        bounds: &[Type],
        operand: ExprId,
        context: Option<&InvocationTypeArgument>,
    ) -> Result<Value> {
        let mut annotations = TypeAnnotations::default();
        let mut descriptors = Vec::new();
        let mut types = Vec::new();
        for (index, syntax) in std::iter::once(first).chain(bounds).enumerate() {
            let (descriptor, ty) = self.annotated_type(syntax, 0)?;
            let ty = ty
                .or_else(|| signature::field(&descriptor))
                .context("invalid intersection bound")?;
            if super::super::super::annotations::has_annotations(syntax) {
                let site = TypeAnnotationTarget::Cast {
                    offset: 0,
                    index: u8::try_from(index)
                        .context("annotated intersection bound index exceeds 255")?,
                };
                annotations.append_code(self.expression_type_annotations(syntax, site)?, 0);
            }
            types.push(ty);
            descriptors.push(descriptor);
        }
        self.class
            .resolver
            .validate_intersection(self.class.owner, &types)?;
        let ty = GenericType::Intersection(types);
        let functional = is_function_operand(get, operand);
        let mut value = if functional {
            self.targeted_expression(
                get,
                operand,
                Some(&InvocationTypeArgument {
                    ty: ty.clone(),
                    erasure: descriptors[0].clone(),
                }),
            )?
        } else {
            self.expression(get, operand)?
        };
        for descriptor in &descriptors {
            self.check_reference_cast(&value, descriptor)?;
        }

        // Keep the required result type at the top of the JVM stack.
        let last = context
            .and_then(|target| {
                descriptors
                    .iter()
                    .position(|bound| *bound == target.erasure)
            })
            .unwrap_or(0);
        for (index, descriptor) in descriptors.iter().enumerate() {
            if index != last && !(functional && *descriptor == value.descriptor) {
                let class = self.pattern_class_index(descriptor)?;
                value.code.indexed(0xc0, class, 1, 1)?;
            }
        }
        let result = descriptors.swap_remove(last);
        value
            .code
            .add_type_annotations(annotations, value.code.position());
        let class = self.pattern_class_index(&result)?;
        value.code.indexed(0xc0, class, 1, 1)?;
        value.descriptor = result;
        value.generic_type = Some(ty);
        Ok(value)
    }

    fn check_reference_cast(&self, value: &Value, target: &str) -> Result<()> {
        let resolver = self.class.resolver;
        let source = self.class.source;
        let compatible = if let Some(GenericType::Intersection(bounds)) = &value.generic_type {
            bounds.iter().all(|bound| {
                bound.descriptor().is_some_and(|descriptor| {
                    resolver.testing_conversion(source, &descriptor, target)
                })
            })
        } else {
            resolver.testing_conversion(source, &value.descriptor, target)
        };
        ensure!(
            compatible,
            "cannot cast JVM type {:?} to {target}",
            value.descriptor
        );
        Ok(())
    }
}

fn is_function_operand(get: &dyn BodySyntax, mut operand: ExprId) -> bool {
    while let ExprKind::Parenthesized(inner) = get.expression(operand).kind {
        operand = inner;
    }
    matches!(
        get.expression(operand).kind,
        ExprKind::MethodReference { .. } | ExprKind::Lambda { .. }
    )
}
