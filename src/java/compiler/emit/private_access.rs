//! Synthetic accessors for Java 8 nestmates and qualified superclass access.

use std::{cell::RefCell, collections::HashMap};

use anyhow::{Context, Result, ensure};

use crate::java::classfile::{PRIVATE, STATIC, SYNTHETIC};

use super::{
    Class, ClassEmitter, JavaVersion, TypeId,
    body::{parameter_slots, slots, type_offset},
    classfile::{Code, Member, Pool},
    method_signature,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Access {
    FieldRead,
    FieldWrite,
    Method,
    Constructor,
}

#[derive(Clone)]
pub(super) struct Accessor {
    pub(super) owner: Class,
    pub(super) name: String,
    pub(super) descriptor: String,
    pub(super) extra_arguments: u16,
}

struct Request {
    kind: Access,
    target: String,
    name: String,
    descriptor: String,
    static_member: bool,
    accessor: Accessor,
}

#[derive(Default)]
pub(super) struct PrivateAccess(RefCell<HashMap<TypeId, Vec<Request>>>);

impl ClassEmitter<'_, '_> {
    pub(super) fn private_accessor(
        &self,
        owner: Class,
        access: u16,
        kind: Access,
        name: &str,
        descriptor: &str,
    ) -> Result<Option<Accessor>> {
        let Class::Source(owner_id) = owner else {
            return Ok(None);
        };
        if self.release != JavaVersion::Java8 || access & PRIVATE == 0 || owner_id == self.owner {
            return Ok(None);
        }
        self.accessor(owner_id, owner, access, kind, name, descriptor)
            .map(Some)
    }

    pub(super) fn superclass_accessor(
        &self,
        owner: TypeId,
        target: Class,
        access: u16,
        kind: Access,
        name: &str,
        descriptor: &str,
    ) -> Result<Accessor> {
        self.accessor(owner, target, access, kind, name, descriptor)
    }

    fn accessor(
        &self,
        owner_id: TypeId,
        target: Class,
        access: u16,
        kind: Access,
        name: &str,
        descriptor: &str,
    ) -> Result<Accessor> {
        let owner = Class::Source(owner_id);
        let target_name = self.internal_name(target);
        let mut requests = self.private_access.0.borrow_mut();
        let requests = requests.entry(owner_id).or_default();
        if let Some(request) = requests.iter().find(|request| {
            request.kind == kind
                && request.target == target_name
                && request.name == name
                && request.descriptor == descriptor
        }) {
            return Ok(request.accessor.clone());
        }

        let static_member = access & STATIC != 0;
        let class = self.internal_name(owner);
        let receiver = if static_member {
            String::new()
        } else {
            format!("L{class};")
        };
        let mut accessor = Accessor {
            owner,
            // A hyphen keeps these JVM names distinct from source declarations.
            name: format!("access-javawc${}", requests.len()),
            descriptor: match kind {
                Access::FieldRead => format!("({receiver}){descriptor}"),
                Access::FieldWrite => format!("({receiver}{descriptor})V"),
                Access::Method => format!("({receiver}{}", &descriptor[1..]),
                Access::Constructor => descriptor.to_owned(),
            },
            extra_arguments: 0,
        };
        if kind == Access::Constructor {
            accessor.name = "<init>".into();
            let constructors = self
                .resolver
                .constructor_descriptors(owner)
                .map_err(|error| anyhow::anyhow!("invalid constructor for access: {error:?}"))?;
            let mut parameters = descriptor
                .strip_suffix(")V")
                .context("invalid constructor descriptor")?
                .to_owned();
            loop {
                // Keep allocation and class initialization ahead of the real
                // argument expressions by using a delegating constructor.
                parameters.push_str("Ljava/lang/Void;");
                accessor.extra_arguments += 1;
                accessor.descriptor = format!("{parameters})V");
                ensure!(
                    parameter_slots(&accessor.descriptor)? < 255,
                    "synthetic constructor exceeds 255 argument slots"
                );
                if !constructors
                    .iter()
                    .any(|source| self.captures.descriptor(owner, source) == accessor.descriptor)
                    && !requests.iter().any(|request| {
                        request.accessor.name == "<init>"
                            && request.accessor.descriptor == accessor.descriptor
                    })
                {
                    break;
                }
            }
        }
        requests.push(Request {
            kind,
            target: target_name,
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
            static_member,
            accessor: accessor.clone(),
        });
        Ok(accessor)
    }
}

impl PrivateAccess {
    pub(super) fn emit(
        &self,
        id: TypeId,
        pool: &mut Pool,
        methods: &mut Vec<Member>,
    ) -> Result<()> {
        let requests = self.0.borrow_mut().remove(&id).unwrap_or_default();
        for request in requests {
            methods.push(request.emit(pool)?);
        }
        Ok(())
    }
}

impl Request {
    fn emit(self, pool: &mut Pool) -> Result<Member> {
        let Accessor {
            name,
            descriptor,
            extra_arguments,
            ..
        } = self.accessor;
        let (parameters, result) =
            method_signature(&descriptor).context("invalid accessor descriptor")?;
        let constructor = self.kind == Access::Constructor;
        let mut code = Code::default();
        let mut local = 0;
        if constructor {
            code.op(&[0x2a], 0, 1)?;
            local += 1;
        }
        for parameter in &parameters[..parameters.len() - usize::from(extra_arguments)] {
            let width = slots(parameter);
            code.local(0x15 + type_offset(parameter), local, 0, width)?;
            local += width;
        }
        let (tag, opcode) = match (self.kind, self.static_member) {
            (Access::FieldRead, true) => (9, 0xb2),
            (Access::FieldRead, false) => (9, 0xb4),
            (Access::FieldWrite, true) => (9, 0xb3),
            (Access::FieldWrite, false) => (9, 0xb5),
            (Access::Method, true) => (10, 0xb8),
            (Access::Method | Access::Constructor, false) => (10, 0xb7),
            (Access::Constructor, true) => unreachable!("constructors are instance members"),
        };
        let target = pool.member(tag, &self.target, &self.name, &self.descriptor)?;
        let width = slots(result);
        code.indexed(opcode, target, local, width)?;
        let opcode = if width == 0 {
            0xb1
        } else {
            0xac + type_offset(result)
        };
        code.op(&[opcode], width, 0)?;
        Ok(Member {
            annotations: Default::default(),
            exceptions: Vec::new(),
            access: SYNTHETIC | if constructor { 0 } else { STATIC },
            name,
            descriptor,
            body: Some(code.body(local + extra_arguments, Vec::new(), Vec::new())?),
            parameters: Vec::new(),
            signature: None,
        })
    }
}
