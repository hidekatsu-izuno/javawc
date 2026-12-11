use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

use anyhow::{Result, ensure};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{CLASS_ID, Kind, Layout, Member, Type, method_object};
use crate::wasm::bytecode::{
    boxing::Primitive,
    concat::word,
    exceptions::{self, Builtin, LinkageFailure, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
};

pub(in crate::wasm::bytecode) const ACCESSORS: [(&str, &str); 6] = [
    ("getName", "()Ljava/lang/String;"),
    ("getType", "()Ljava/lang/Class;"),
    ("getGenericSignature", "()Ljava/lang/String;"),
    ("getAccessor", "()Ljava/lang/reflect/Method;"),
    ("getDeclaringRecord", "()Ljava/lang/Class;"),
    ("toString", "()Ljava/lang/String;"),
];
pub(in crate::wasm::bytecode) const RECORD_COMPONENT_FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];
pub(in crate::wasm::bytecode) const RECORD_COMPONENT_OWNER: u32 = 4;
pub(in crate::wasm::bytecode) const RECORD_COMPONENT_INDEX: u32 = ACCESSORS.len() as u32;

pub(in crate::wasm::bytecode) struct Records {
    component: u32,
    array: u32,
    by_owner: BTreeMap<u32, Result<Vec<Component>, MissingType>>,
}

struct MissingType {
    no_class_def: u32,
    class_not_found: u32,
    type_name: u32,
    cause_name: u32,
}

impl MissingType {
    fn emit(&self, code: &mut Vec<W<'static>>) {
        code.extend(exceptions::new_throwable(
            self.class_not_found,
            W::RefNull(NULL_REF),
            W::Call(self.cause_name),
            true,
        ));
        code.push(W::LocalSet(2));
        code.extend(exceptions::new_throwable(
            self.no_class_def,
            W::LocalGet(2),
            W::Call(self.type_name),
            true,
        ));
        code.push(W::Throw(TAG));
    }
}

struct Component {
    name: u32,
    mirror: u32,
    signature: Option<u32>,
    accessor: Option<u32>,
    owner: u32,
    display: u32,
}

impl Records {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            component: linker.builtin_instance(Builtin::RecordComponent),
            array: linker
                .classes
                .load("[Ljava/lang/reflect/RecordComponent;")?,
            by_owner: BTreeMap::new(),
        })
    }

    pub(super) fn scan<'a, R: Read + Seek>(
        &mut self,
        owner: u32,
        methods: impl Iterator<Item = (u32, &'a Member)> + Clone,
        linker: &mut Linker<R>,
    ) -> Result<()> {
        if self.by_owner.contains_key(&owner) {
            return Ok(());
        }
        let Some(file) = linker.classes.file(owner) else {
            return Ok(());
        };
        let Some(components) = file.record_components() else {
            return Ok(());
        };
        let owner_mirror = linker.class_mirror(owner).1;
        let mut metadata = Vec::with_capacity(components.len());
        for component in components {
            let mut descriptor = component.descriptor.as_str();
            let kind = match Type::parse(&mut descriptor, linker) {
                Ok(kind) => kind,
                Err(error) => {
                    let Some(missing) = error
                        .downcast_ref::<LinkageFailure>()
                        .filter(|failure| failure.class == Builtin::NoClassDefFoundError)
                        .and_then(|failure| failure.message.as_deref())
                    else {
                        return Err(error);
                    };
                    let descriptor = component.descriptor.as_str();
                    let element = descriptor.trim_start_matches('[');
                    let name = if descriptor.starts_with('[')
                        && element
                            .strip_prefix('L')
                            .and_then(|name| name.strip_suffix(';'))
                            == Some(missing)
                    {
                        descriptor
                    } else {
                        missing
                    };
                    // A record can be loaded before its component types are resolved.
                    // Raise the deferred error only when its components are requested.
                    self.by_owner.insert(
                        owner,
                        Err(MissingType {
                            no_class_def: linker.exception(Builtin::NoClassDefFoundError),
                            class_not_found: linker.exception(Builtin::ClassNotFoundException),
                            type_name: word(name, linker),
                            cause_name: word(&missing.replace('/', "."), linker),
                        }),
                    );
                    return Ok(());
                }
            };
            ensure!(
                descriptor.is_empty() && kind.value().is_some(),
                "invalid record component type"
            );
            let accessor_descriptor = format!("(){}", component.descriptor);
            let accessor = methods.clone().find_map(|(id, method)| {
                (method.kind == Kind::Method
                    && method.reference.name == component.name
                    && method.reference.descriptor == accessor_descriptor)
                    .then_some(id)
            });
            let display = format!("{} {}", type_name(&component.descriptor), component.name);
            metadata.push(Component {
                name: word(&component.name, linker),
                mirror: kind.mirror(linker),
                signature: component
                    .signature
                    .as_ref()
                    .map(|signature| word(signature, linker)),
                accessor,
                owner: owner_mirror,
                display: word(&display, linker),
            });
        }
        self.by_owner.insert(owner, Ok(metadata));
        Ok(())
    }

    pub(super) fn emit(&self, layout: Layout, code: &mut Vec<W<'static>>) {
        code.extend(Layout::field(layout.class, 0, CLASS_ID));
        code.push(W::LocalSet(1));
        for (&owner, components) in &self.by_owner {
            code.extend([
                W::LocalGet(1),
                W::I32Const(owner as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            let components = match components {
                Ok(components) => components,
                Err(missing) => {
                    missing.emit(code);
                    code.push(W::End);
                    continue;
                }
            };
            for (index, component) in components.iter().enumerate() {
                code.extend([
                    W::Call(component.name),
                    W::Call(component.mirror),
                    component.signature.map_or(W::RefNull(NULL_REF), W::Call),
                ]);
                if let Some(id) = component.accessor {
                    method_object(
                        Kind::Method,
                        layout.member_types[Kind::Method as usize].0,
                        id,
                        layout.linked_method,
                        code,
                    );
                } else {
                    code.push(W::RefNull(NULL_REF));
                }
                code.extend([
                    W::Call(component.owner),
                    W::Call(component.display),
                    W::I32Const(index as i32),
                    W::StructNew(self.component),
                ]);
            }
            code.extend([
                W::ArrayNewFixed {
                    array_type_index: self.array,
                    array_size: components.len() as u32,
                },
                W::Return,
                W::End,
            ]);
        }
        code.push(W::RefNull(NULL_REF));
    }
}

fn type_name(descriptor: &str) -> String {
    let component = descriptor.trim_start_matches('[');
    let dimensions = descriptor.len() - component.len();
    let name = if let Some(class) = component
        .strip_prefix('L')
        .and_then(|name| name.strip_suffix(';'))
    {
        class.replace('/', ".")
    } else {
        Primitive::of(component.as_bytes()[0])
            .unwrap()
            .name()
            .into()
    };
    name + &"[]".repeat(dimensions)
}
