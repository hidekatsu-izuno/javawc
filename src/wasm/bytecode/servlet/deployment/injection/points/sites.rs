//! Build the annotated declaration graph separately from resolved injection types.
//! A field declared as T remains T here, even when lookup has bound T to a class.
use super::*;
use crate::java::classfile::SYNTHETIC;
use std::collections::BTreeSet;

const DECLARING: u32 = 6;
const FIELDS: u32 = 7;
const METHODS: u32 = 8;
const CTORS: u32 = 9;

use crate::wasm::bytecode::Code;
#[derive(Clone, Copy)]
struct Scope {
    owner: u32,
    executable: Option<(u32, bool)>,
}

impl Scope {
    fn emit<R: Read + Seek>(self, ty: &Type, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
        l.typed_references.register(ty);
        let mut plan = std::mem::take(&mut l.generic_queries);
        let result = plan.site_type(ty, self.owner, self.executable, l);
        l.generic_queries = plan;
        c.extend(result?);
        Ok(())
    }

    fn closure<R: Read + Seek>(
        self,
        ty: &Type,
        array: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let count = match ty {
            Type::Variable(_) => 0,
            Type::Class {
                name, arguments, ..
            } => {
                let class = l.classes.load(name)?;
                let mut types = BTreeSet::from([OBJECT]);
                let mut current = Some(class);
                while let Some(owner) = current {
                    types.insert(owner);
                    types.extend(l.classes.superinterfaces(owner));
                    current = l.classes.parent(owner);
                }
                for &parent in &types {
                    if parent == class {
                        self.emit(ty, l, c)?;
                    } else {
                        let args = generics::arguments(class, arguments, parent, l)?;
                        if args.is_empty() {
                            c.push(W::Call(l.class_mirror(parent).1));
                        } else {
                            self.emit(
                                &Type::Class {
                                    name: l.classes.name(parent).into(),
                                    arguments: args,
                                    owner: None,
                                },
                                l,
                                c,
                            )?;
                        }
                    }
                }
                types.len() as u32
            }
            Type::Primitive(_) => {
                self.emit(ty, l, c)?;
                1
            }
            Type::Array(_) => {
                self.emit(ty, l, c)?;
                c.push(W::Call(l.class_mirror(OBJECT).1));
                2
            }
        };
        c.push(W::ArrayNewFixed {
            array_type_index: array,
            array_size: count,
        });
        Ok(())
    }
}

fn markers<R: Read + Seek>(
    bean: Option<u32>,
    owner: u32,
    file: &crate::java::classfile::ClassFile,
    member: Option<&MethodRef>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let Some(class) = bean else {
        c.push(W::RefNull(NULL_REF));
        return Ok(());
    };
    let added = l.bean_discovery.site_markers(class, owner, file, member)?;
    emit_annotations(&added, l, c)
}

// The lookup used for portable events must use the same declaration
// order and synthetic-member exclusions as the annotated view builder.
fn declarations(
    file: &crate::java::classfile::ClassFile,
) -> impl Iterator<Item = (u32, &String, &String, u16, &Option<String>)> {
    file.fields
        .iter()
        .map(|f| (FIELDS, &f.name, &f.descriptor, f.access, &f.signature))
        .chain(file.methods.iter().map(|m| {
            (
                if m.name == CONSTRUCTOR {
                    CTORS
                } else {
                    METHODS
                },
                &m.name,
                &m.descriptor,
                m.access,
                &m.signature,
            )
        }))
        .filter(|(_, name, _, access, _)| *name != "<clinit>" && access & SYNTHETIC == 0)
}

impl AnnotatedTypes {
    // The declaring AnnotatedType is already on the operand stack.
    pub(in crate::wasm::bytecode::servlet::deployment::injection) fn member<R: Read + Seek>(
        owner: u32,
        member: &MethodRef,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<()> {
        let kind = if member.descriptor.starts_with('(') {
            METHODS
        } else {
            FIELDS
        };
        let mut hierarchy = vec![];
        let mut current = Some(owner);
        while let Some(class) = current {
            let Some(file) = l.classes.file(class) else {
                break;
            };
            hierarchy.push(file);
            current = l.classes.parent(class);
        }
        let index = hierarchy
            .iter()
            .rev()
            .flat_map(|file| declarations(file).map(move |d| (&file.name, d)))
            .filter(|(_, d)| d.0 == kind)
            .position(|(class, (_, name, desc, _, _))| {
                class == &member.class && name == &member.name && desc == &member.descriptor
            })
            .context("missing annotated producer or disposer")?;
        let site = l.builtin_instance(Builtin::Cdi(C::TypeSite));
        let array = l.classes.load("[Ljava/lang/Object;")?;
        c.extend([
            cast(site),
            W::StructGet {
                struct_type_index: site,
                field_index: kind - FIELDS + 1,
            },
            cast(array),
            W::I32Const(index as i32),
            W::ArrayGet(array),
        ]);
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Sites(HashMap<MethodRef, (u32, i32)>);
impl Sites {
    pub(super) fn load(&self, target: &MethodRef, array: u32, c: &mut Code) -> Result<()> {
        let &(local, index) = self.0.get(target).context("missing CDI member site")?;
        c.extend([
            W::LocalGet(local),
            cast(array),
            W::I32Const(index),
            W::ArrayGet(array),
        ]);
        Ok(())
    }

    // Each caller has already opened a branch for one bean or class. If a
    // declaration cannot be resolved, only that branch should throw. None
    // means the branch now ends in a throw and needs no more member code.
    pub(super) fn build<R: Read + Seek>(
        class: u32,
        bean: Option<u32>,
        array: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Option<Self>> {
        let start = c.len();
        match Self::build_view(class, bean, array, l, c) {
            Ok(sites) => Ok(Some(sites)),
            Err(error) => {
                c.truncate(start);
                c.extend(
                    crate::wasm::bytecode::reflection::generic::Plan::site_error(
                        error, DECLARING, l,
                    )?,
                );
                Ok(None)
            }
        }
    }

    fn build_view<R: Read + Seek>(
        class: u32,
        bean: Option<u32>,
        array: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Self> {
        let mut result = Self::default();
        let mut hierarchy = Vec::new();
        let mut current = Some(class);
        while let Some(owner) = current {
            let Some(file) = l.classes.file(owner) else {
                break;
            };
            hierarchy.push((owner, file));
            current = l.classes.parent(owner);
        }
        // Preserve the complete SPI member sets. Injection needs a different
        // view, in superclass order with fields before methods at each level.
        let mut target_sites = Vec::new();
        let mut counts = [0i32; 3];
        for (owner, file) in hierarchy.into_iter().rev() {
            let scope = Scope {
                owner,
                executable: None,
            };
            let mut entries = Vec::new();
            counts[2] = 0;
            let inherited = counts;
            let name = l.classes.name(owner).to_owned();
            for (kind, member, desc, access, sig) in declarations(&file) {
                let target = MethodRef {
                    class: name.clone(),
                    name: member.clone(),
                    descriptor: desc.clone(),
                };
                let index = &mut counts[(kind - FIELDS) as usize];
                result.0.insert(target.clone(), (kind, *index));
                if kind != CTORS && access & STATIC == 0 {
                    let annotations = match bean {
                        Some(bean) => l
                            .bean_discovery
                            .member_annotations(bean, &file, member, desc)?,
                        None => file.runtime_member_annotations(member, desc, kind == FIELDS)?,
                    };
                    if (injected(&annotations)
                        || annotations.iter().any(|a| {
                            matches!(
                                a.descriptor.as_str(),
                                "Ljakarta/annotation/PostConstruct;"
                                    | "Ljakarta/annotation/PreDestroy;"
                            )
                        }))
                        && (kind == FIELDS || !overridden(class, owner, member, desc, access, l))
                    {
                        target_sites.push((kind, *index));
                    }
                }
                entries.push((kind, *index, target, access, sig.as_deref()));
                *index += 1;
            }
            // Each child retains the parent sites with their original declaring types.
            for (i, count) in counts.into_iter().enumerate() {
                let local = FIELDS + i as u32;
                c.extend([W::I32Const(count), W::ArrayNewDefault(array)]);
                if inherited[i] > 0 {
                    c.extend([
                        W::LocalTee(TYPE),
                        cast(array),
                        W::I32Const(0),
                        W::LocalGet(local),
                        cast(array),
                        W::I32Const(0),
                        W::I32Const(inherited[i]),
                        W::ArrayCopy {
                            array_type_index_dst: array,
                            array_type_index_src: array,
                        },
                        W::LocalGet(TYPE),
                    ]);
                }
                c.push(W::LocalSet(local));
            }
            c.extend([
                W::Call(l.class_mirror(owner).1),
                W::LocalGet(FIELDS),
                W::LocalGet(METHODS),
                W::LocalGet(CTORS),
            ]);
            let arguments = file
                .signature
                .as_deref()
                .and_then(signatures::class)
                .map(|sig| {
                    sig.parameters
                        .into_iter()
                        .map(|p| Argument::Exact(Type::Variable(p.name)))
                        .collect()
                })
                .unwrap_or_default();
            let own_type = Type::Class {
                name,
                arguments,
                owner: None,
            };
            scope.closure(&own_type, array, l, c)?;
            markers(bean, owner, &file, None, l, c)?;
            c.extend([
                W::RefNull(NULL_REF),
                W::StructNew(l.builtin_instance(Builtin::Cdi(C::TypeSite))),
                W::LocalSet(DECLARING),
            ]);
            // A fresh AnnotatedType owns its inherited CDI members. Their
            // reflection handles still refer to the original Java declaration.
            if bean.is_none() && owner == class {
                for (local, kind) in [(FIELDS, C::FieldSite), (METHODS, C::MethodSite)] {
                    let count = inherited[(local - FIELDS) as usize];
                    if count == 0 {
                        continue;
                    }
                    let site = l.builtin_instance(Builtin::Cdi(kind));
                    for index in 0..count {
                        c.extend([
                            W::LocalGet(local),
                            cast(array),
                            W::I32Const(index),
                            W::ArrayGet(array),
                            cast(site),
                            W::LocalGet(DECLARING),
                            W::StructSet {
                                struct_type_index: site,
                                field_index: 5,
                            },
                        ]);
                    }
                }
            }
            for (kind, index, target, access, signature) in entries {
                c.extend([W::LocalGet(kind), cast(array), W::I32Const(index)]);
                let id = l.injection_member(owner, &target, c)?;
                let signature = signature.unwrap_or(&target.descriptor);
                let is_static = W::I32Const(i32::from(access & STATIC != 0));
                if kind == FIELDS {
                    let ty = signatures::field(signature).context("invalid annotated field")?;
                    scope.emit(&ty, l, c)?;
                    c.extend([is_static, W::RefNull(NULL_REF)]);
                    scope.closure(&ty, array, l, c)?;
                    c.push(W::LocalGet(DECLARING));
                    markers(bean, owner, &file, Some(&target), l, c)?;
                    c.push(W::StructNew(l.builtin_instance(Builtin::Cdi(C::FieldSite))));
                } else {
                    let ctor = kind == CTORS;
                    let site = if ctor {
                        C::ConstructorSite
                    } else {
                        C::MethodSite
                    };
                    let sig = signatures::method(signature).context("invalid annotated method")?;
                    l.generic_queries.site_parameters(id, &sig.parameters);
                    let method = Scope {
                        owner,
                        executable: Some((id, ctor)),
                    };
                    c.push(W::LocalTee(MEMBER));
                    if ctor {
                        c.push(W::Call(l.class_mirror(owner).1));
                    } else {
                        method.emit(&sig.result, l, c)?;
                    }
                    c.extend([
                        is_static,
                        W::I32Const(sig.formals.len() as i32),
                        W::ArrayNewDefault(array),
                        W::LocalTee(PARAMETERS),
                    ]);
                    method.closure(if ctor { &own_type } else { &sig.result }, array, l, c)?;
                    c.push(W::LocalGet(DECLARING));
                    markers(bean, owner, &file, Some(&target), l, c)?;
                    c.extend([
                        W::StructNew(l.builtin_instance(Builtin::Cdi(site))),
                        W::LocalTee(CALLABLE),
                    ]);
                    let added = match bean {
                        Some(bean) => l
                            .bean_discovery
                            .parameter_site_markers(bean, &file, &target)?,
                        None => Vec::new(),
                    };
                    for (pos, ty) in sig.formals.iter().enumerate() {
                        c.extend([
                            W::LocalGet(PARAMETERS),
                            cast(array),
                            W::I32Const(pos as i32),
                            W::LocalGet(MEMBER),
                        ]);
                        method.emit(ty, l, c)?;
                        c.extend([W::I32Const(pos as i32), W::LocalGet(CALLABLE)]);
                        method.closure(ty, array, l, c)?;
                        emit_annotations(
                            added.get(pos).map(Vec::as_slice).unwrap_or_default(),
                            l,
                            c,
                        )?;
                        c.extend([
                            W::StructNew(l.builtin_instance(Builtin::Cdi(C::ParameterSite))),
                            W::ArraySet(array),
                        ]);
                    }
                }
                c.push(W::ArraySet(array));
            }
        }
        let site = l.builtin_instance(Builtin::Cdi(C::TypeSite));
        c.extend([W::LocalGet(DECLARING), cast(site)]);
        for &(local, index) in &target_sites {
            c.extend([
                W::LocalGet(local),
                cast(array),
                W::I32Const(index),
                W::ArrayGet(array),
            ]);
        }
        c.extend([
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: target_sites.len() as u32,
            },
            W::StructSet {
                struct_type_index: site,
                field_index: 6,
            },
        ]);
        Ok(result)
    }
}

pub(super) fn cast(id: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(id))
}

// createAnnotatedType describes the original class even if CDI enhancement
// added injection markers to a managed bean of the same type.
#[derive(Default)]
pub(in crate::wasm::bytecode) struct AnnotatedTypes {
    linked: BTreeSet<u32>,
    row_sizes: Vec<usize>,
    code: Code,
}

impl AnnotatedTypes {
    pub(in crate::wasm::bytecode) fn expand<R: Read + Seek>(
        &mut self,
        l: &mut Linker<R>,
    ) -> Result<()> {
        let array = l.classes.load("[Ljava/lang/Object;")?;
        for class in l.reflected_classes() {
            if !self.linked.insert(class) || l.classes.file(class).is_none() {
                continue;
            }
            let c = &mut self.code;
            let start = c.len();
            c.extend([
                W::LocalGet(0),
                W::Call(l.class_mirror(class).1),
                W::RefEq,
                W::If(BlockType::Empty),
            ]);
            if Sites::build(class, None, array, l, c)?.is_some() {
                c.extend([W::LocalGet(DECLARING), W::Return]);
            }
            c.push(W::End);
            self.row_sizes.push(c.len() - start);
        }
        Ok(())
    }

    fn signature() -> Signature {
        Signature {
            params: vec![Value::Ref(OBJECT)],
            result: Some(Value::Ref(OBJECT)),
        }
    }

    // A large deployment can generate millions of instructions here. Keep
    // each class graph intact so its locals and deferred exceptions never
    // cross a page boundary. A null result means the class was not on this page.
    pub(in crate::wasm::bytecode) fn finalize_pages(
        &mut self,
        mut register: impl FnMut(u32, Signature, Body) -> u32,
    ) {
        let ranges = crate::wasm::bytecode::reflection::executable_pages::ranges(
            self.row_sizes.iter().copied(),
        );
        if ranges.is_empty() {
            return;
        }
        let mut rows = std::mem::take(&mut self.code).into_iter();
        for range in ranges {
            let first = range.start as u32;
            let count: usize = self.row_sizes[range].iter().sum();
            let mut page: Code = rows.by_ref().take(count).collect();
            page.extend([W::RefNull(NULL_REF), W::End]);
            let function = register(
                first,
                Self::signature(),
                Body::new([PAYLOAD; CTORS as usize], page),
            );
            self.code.extend([
                W::LocalGet(0),
                W::Call(function),
                W::LocalTee(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
            ]);
        }
        debug_assert!(rows.next().is_none());
    }

    pub(in crate::wasm::bytecode) fn body(&mut self) -> (Signature, Body) {
        let mut code = std::mem::take(&mut self.code);
        code.extend([W::RefNull(NULL_REF), W::End]);
        (
            Self::signature(),
            Body::new([PAYLOAD; CTORS as usize], code),
        )
    }
}
