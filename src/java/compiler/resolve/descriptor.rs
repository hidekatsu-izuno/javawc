use std::collections::HashSet;

use super::{Class, Keyword, LookupError, ResolvedType, Resolver, TypeId, TypeOrigin, syntax};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DescriptorError {
    Name(LookupError),
    CyclicErasure { owner: TypeId, index: usize },
    CyclicMethodErasure { index: usize },
    TooManyArrayDimensions,
    InvalidPrimitive(Keyword),
}

impl Resolver<'_, '_> {
    pub(in crate::java::compiler) fn source_method_descriptor(
        &self,
        owner: TypeId,
        method: &syntax::members::MethodDeclaration,
    ) -> Result<String, DescriptorError> {
        use syntax::members::MethodResult;
        let mut descriptor =
            self.formal_descriptor(owner, &method.parameters.formals, &method.type_parameters)?;
        match &method.result {
            MethodResult::Void { .. } => descriptor.push('V'),
            MethodResult::Type(ty) => descriptor.push_str(&self.erase_type(
                self.declarations.ty(owner).source,
                Some(owner),
                ty,
                method.dimensions.len(),
                &method.type_parameters,
            )?),
        }
        Ok(descriptor)
    }

    /// Return the JVM field descriptor of a source type after erasure.
    pub fn erased_descriptor(
        &self,
        source: usize,
        owner: Option<TypeId>,
        ty: &syntax::Type,
    ) -> Result<String, DescriptorError> {
        self.descriptor_with_dimensions(source, owner, ty, 0)
    }

    pub(in crate::java::compiler) fn descriptor_with_dimensions<'a>(
        &'a self,
        source: usize,
        owner: Option<TypeId>,
        ty: &'a syntax::Type,
        dimensions: usize,
    ) -> Result<String, DescriptorError> {
        self.erase_type(source, owner, ty, dimensions, &[])
    }

    pub(in crate::java::compiler) fn erase_type<'a>(
        &'a self,
        mut source: usize,
        mut owner: Option<TypeId>,
        mut ty: &'a syntax::Type,
        mut dimensions: usize,
        mut method_parameters: &'a [syntax::TypeParameter],
    ) -> Result<String, DescriptorError> {
        let mut seen = HashSet::new();
        let mut seen_method_parameters = HashSet::new();
        let mut in_bound = false;
        loop {
            dimensions += ty.dimensions.len();
            if dimensions > 255 {
                return Err(DescriptorError::TooManyArrayDimensions);
            }
            if let syntax::TypeKind::Named(segments) = &ty.kind
                && let [segment] = segments.as_slice()
                && owner.is_none_or(|owner| {
                    self.declarations
                        .local_type_at(owner, &segment.name.text, ty.span.start)
                        .is_none()
                })
                && let Some((index, parameter)) = method_parameters
                    .iter()
                    .enumerate()
                    .find(|(_, parameter)| parameter.name.text == segment.name.text)
            {
                if !seen_method_parameters.insert(index) {
                    return Err(DescriptorError::CyclicMethodErasure { index });
                }
                let Some(bound) = parameter.bounds.first() else {
                    return Ok(object_descriptor(dimensions));
                };
                ty = bound;
                continue;
            }
            let resolved = self
                .resolve_type_syntax(source, owner, ty, in_bound)
                .map_err(DescriptorError::Name)?;
            match resolved {
                ResolvedType::Primitive(keyword) => {
                    let code = match keyword {
                        Keyword::Boolean => 'Z',
                        Keyword::Byte => 'B',
                        Keyword::Char => 'C',
                        Keyword::Short => 'S',
                        Keyword::Int => 'I',
                        Keyword::Long => 'J',
                        Keyword::Float => 'F',
                        Keyword::Double => 'D',
                        _ => return Err(DescriptorError::InvalidPrimitive(keyword)),
                    };
                    let mut result = "[".repeat(dimensions);
                    result.push(code);
                    return Ok(result);
                }
                ResolvedType::Class(class) => return Ok(self.class_descriptor(class, dimensions)),
                ResolvedType::EnclosingParameter { local, index } => {
                    let declaration = self.declarations.ty(local);
                    method_parameters = declaration.local.as_ref().unwrap().type_parameters();
                    let Some(bound) = method_parameters[index].bounds.first() else {
                        return Ok(object_descriptor(dimensions));
                    };
                    seen_method_parameters.clear();
                    seen_method_parameters.insert(index);
                    ty = bound;
                    source = declaration.source;
                    owner = declaration.enclosing_type;
                    in_bound = true;
                }
                ResolvedType::TypeParameter {
                    owner: declaration,
                    index,
                } => {
                    if !seen.insert((declaration, index)) {
                        return Err(DescriptorError::CyclicErasure {
                            owner: declaration,
                            index,
                        });
                    }
                    let parameter_owner = self.declarations.ty(declaration);
                    let TypeOrigin::Explicit(tree) = parameter_owner.origin else {
                        unreachable!("only explicit types declare type parameters")
                    };
                    let Some(bound) = tree.parameters[index].bounds.first() else {
                        return Ok(object_descriptor(dimensions));
                    };
                    ty = bound;
                    source = parameter_owner.source;
                    owner = Some(declaration);
                    method_parameters = &[];
                    in_bound = true;
                }
            }
        }
    }

    pub(super) fn class_descriptor(&self, class: Class, dimensions: usize) -> String {
        format!(
            "{}L{};",
            "[".repeat(dimensions),
            self.binary_name(class).replace('.', "/")
        )
    }

    pub(in crate::java::compiler) fn formal_descriptor(
        &self,
        owner: TypeId,
        formals: &[syntax::members::Parameter],
        type_parameters: &[syntax::TypeParameter],
    ) -> Result<String, DescriptorError> {
        let source = self.declarations.ty(owner).source;
        let mut descriptor = String::from("(");
        for parameter in formals {
            descriptor.push_str(&self.erase_type(
                source,
                Some(owner),
                &parameter.ty,
                parameter.dimensions.len() + usize::from(parameter.varargs.is_some()),
                type_parameters,
            )?);
        }
        descriptor.push(')');
        Ok(descriptor)
    }
}

fn object_descriptor(dimensions: usize) -> String {
    format!("{}Ljava/lang/Object;", "[".repeat(dimensions))
}

pub(super) fn split_type(descriptor: &str) -> Option<(&str, &str)> {
    let component = descriptor.trim_start_matches('[');
    let rank = descriptor.len() - component.len();
    if rank > 255 {
        return None;
    }
    let scalar = match component.as_bytes().first()? {
        b'Z' | b'B' | b'C' | b'S' | b'I' | b'J' | b'F' | b'D' => 1,
        b'L' => {
            let end = component.find(';')?;
            let name = component.get(1..end)?;
            if name.is_empty() || name.contains(['.', '[', '(', ')']) {
                return None;
            }
            end + 1
        }
        _ => return None,
    };
    Some(descriptor.split_at(rank + scalar))
}
