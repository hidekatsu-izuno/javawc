//! Logical Java fields of WasmGC objects crossing the archive runtime ABI.

use wasmtime::{
    AsContextMut, FieldType, HeapType, Result, Rooted, StorageType, StructRef, StructRefPre,
    StructType, Val, ValType,
};

// WasmGC roots are reusable only by modules with matching concrete types.
#[derive(Hash)]
pub(super) struct StructKey(pub(super) StructType);

impl PartialEq for StructKey {
    fn eq(&self, other: &Self) -> bool {
        StructType::eq(&self.0, &other.0)
    }
}

impl Eq for StructKey {}

fn header(ty: &StructType) -> usize {
    // Archive modules linked with identity hashes prepend a nullable i31 hash.
    // Earlier archives and modules without identity hashing have payload only.
    usize::from(ty.field(0).is_some_and(|field| {
        matches!(field.element_type(), StorageType::ValType(ValType::Ref(reference))
            if matches!(reference.heap_type(), HeapType::I31))
    }))
}

pub(in crate::runtime_cli) trait PayloadType {
    fn payload_field(&self, index: usize) -> Option<FieldType>;
    fn payload_fields(&self) -> impl ExactSizeIterator<Item = FieldType> + '_;
}

impl PayloadType for StructType {
    fn payload_field(&self, index: usize) -> Option<FieldType> {
        self.field(index + header(self))
    }

    fn payload_fields(&self) -> impl ExactSizeIterator<Item = FieldType> + '_ {
        self.fields().skip(header(self))
    }
}

pub(in crate::runtime_cli) trait Payload {
    fn payload_field(&self, store: impl AsContextMut, index: usize) -> Result<Val>;
    fn set_payload_field(&self, store: impl AsContextMut, index: usize, value: Val) -> Result<()>;
}

impl Payload for StructRef {
    fn payload_field(&self, mut store: impl AsContextMut, index: usize) -> Result<Val> {
        let offset = header(&self.ty(store.as_context())?);
        self.field(store.as_context_mut(), index + offset)
    }

    fn set_payload_field(
        &self,
        mut store: impl AsContextMut,
        index: usize,
        value: Val,
    ) -> Result<()> {
        let offset = header(&self.ty(store.as_context())?);
        self.set_field(store.as_context_mut(), index + offset, value)
    }
}

pub(in crate::runtime_cli) struct PayloadAllocator {
    allocator: StructRefPre,
    header: bool,
}

impl PayloadAllocator {
    pub fn new(store: impl AsContextMut, ty: StructType) -> Self {
        let header = header(&ty) != 0;
        Self {
            allocator: StructRefPre::new(store, ty),
            header,
        }
    }

    pub fn allocate(
        store: impl AsContextMut,
        allocator: &Self,
        values: &[Val],
    ) -> Result<Rooted<StructRef>> {
        if allocator.header {
            let fields: Vec<_> = std::iter::once(Val::AnyRef(None))
                .chain(values.iter().cloned())
                .collect();
            StructRef::new(store, &allocator.allocator, &fields)
        } else {
            StructRef::new(store, &allocator.allocator, values)
        }
    }
}
