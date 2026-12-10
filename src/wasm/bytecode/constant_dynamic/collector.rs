//! Materializes the trailing array for ConstantBootstraps.invoke varargs handles.

use std::io::{Read, Seek};

use anyhow::{Context, Result, bail};
use wasm_encoder::{HeapType, Instruction as W};

use super::{Linker, Primitive, Resolution, Type, adapt_argument};
use crate::wasm::bytecode::arrays::Component;

pub(super) struct Collector {
    array: u32,
    component: Type,
}

impl Collector {
    pub(super) fn new<R: Read + Seek>(last: Option<Type>, linker: &Linker<R>) -> Result<Self> {
        let Some(Type::Reference(array)) = last else {
            bail!("varargs method handle requires a trailing array parameter");
        };
        let component = match linker
            .classes
            .component(array)
            .context("varargs parameter is not an array")?
        {
            Component::Primitive(descriptor) => Type::Primitive(Primitive::of(descriptor).unwrap()),
            Component::Reference(class) => Type::Reference(class),
        };
        Ok(Self { array, component })
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        arguments: &[(u32, Type)],
        linker: &mut Linker<R>,
        resolution: &mut Resolution,
    ) -> Result<Type> {
        let array = self.array;
        let kind = Type::Reference(array);
        resolution.code.extend([
            W::I32Const(arguments.len() as i32),
            W::ArrayNewDefault(array),
        ]);
        let storage = resolution.save(kind);
        for (index, &(local, argument)) in arguments.iter().enumerate() {
            resolution.code.extend([
                W::LocalGet(storage),
                W::RefCastNonNull(HeapType::Concrete(array)),
                W::I32Const(index as i32),
                W::LocalGet(local),
            ]);
            adapt_argument(argument, self.component, linker, &mut resolution.code)?;
            resolution.code.push(W::ArraySet(array));
        }
        resolution.code.push(W::LocalGet(storage));
        Ok(kind)
    }
}
