use crate::runtime_cli::archive::object::Payload as _;

use std::{collections::HashMap, mem, sync::Arc};

use wasmtime::{
    ArrayRef, ArrayRefPre, Caller, Linker, Result, Rooted, StructRef, Val, ensure, error::Context,
};

use super::{Entry, Id, Kind, Location, Tree, Xml, abi, doc, xml};
use javawc::wasm::archive_runtime::Import;

impl Xml {
    fn adopt(
        &self,
        destination: &Self,
        relocate_wrappers: impl FnOnce(&[(Id, Id)]) -> Result<()>,
    ) -> Result<i32> {
        let target = destination.location();
        ensure!(target.id == 0, "DOM adoption target must be a document");
        loop {
            let origin = self.location();
            if Arc::ptr_eq(&origin.tree, &target.tree) {
                let mut tree = origin.tree.lock().expect("DOM tree");
                if !self.at_location(&origin, &tree) {
                    continue;
                }
                if origin.id == 0 {
                    return Ok(doc::DOM_NOT_SUPPORTED_ERR);
                }
                tree.detach_for_adoption(origin.id);
                return Ok(0);
            }
            if origin.id == 0 {
                return Ok(doc::DOM_NOT_SUPPORTED_ERR);
            }

            // Both arenas stay locked during the transfer. Acquire them in address order.
            let (mut source, mut destination) =
                if Arc::as_ptr(&origin.tree) < Arc::as_ptr(&target.tree) {
                    let source = origin.tree.lock().expect("source DOM tree");
                    let destination = target.tree.lock().expect("destination DOM tree");
                    (source, destination)
                } else {
                    let destination = target.tree.lock().expect("destination DOM tree");
                    let source = origin.tree.lock().expect("source DOM tree");
                    (source, destination)
                };
            if !self.at_location(&origin, &source) {
                continue;
            }

            let subtree = source.subtree(origin.id);
            let slots = destination
                .free
                .iter()
                .rev()
                .copied()
                .chain(destination.nodes.len()..);
            let moves: Vec<_> = subtree.into_iter().zip(slots).collect();
            let remap: HashMap<_, _> = moves.iter().copied().collect();
            let registered: Vec<_> = moves
                .iter()
                .copied()
                .filter(|&(id, _)| source.nodes[id].handle.strong_count() != 0)
                .collect();
            let extra_slots = moves.len().saturating_sub(destination.free.len());
            destination.nodes.try_reserve(extra_slots)?;
            source.free.try_reserve(moves.len())?;

            // Prepare and move guest cache entries before changing the native tree.
            // In particular, Wasm GC allocation may trap.
            relocate_wrappers(&registered)?;
            source.detach_for_adoption(origin.id);
            for (old, new) in moves {
                let mut entry = mem::replace(&mut source.nodes[old], Entry::new(Kind::Vacant));
                source.free.push(old);
                entry.remap(&remap);
                if let Some(handle) = entry.handle.upgrade() {
                    *handle.lock().expect("DOM node location") = Location {
                        tree: Arc::clone(&target.tree),
                        id: new,
                    };
                }
                let inserted = destination.insert_entry(entry);
                debug_assert_eq!(inserted, new);
            }
            source.revision += 1;
            destination.revision += 1;
            return Ok(0);
        }
    }
}

impl Tree {
    fn detach_for_adoption(&mut self, id: Id) {
        if let Some(owner) = self.nodes[id].attribute().and_then(|attr| attr.owner) {
            self.remove_attribute(owner, id, true);
        } else {
            self.unlink(id);
        }
    }

    fn subtree(&self, id: Id) -> Vec<Id> {
        let mut nodes = vec![id];
        let mut cursor = 0;
        while let Some(&id) = nodes.get(cursor) {
            nodes.extend_from_slice(self.nodes[id].attributes());
            nodes.extend(self.children(id));
            cursor += 1;
        }
        nodes
    }
}

impl Entry {
    fn remap(&mut self, ids: &HashMap<Id, Id>) {
        let remap = |id: Option<Id>| id.map(|id| ids[&id]);
        self.parent = remap(self.parent);
        self.previous = remap(self.previous);
        self.next = remap(self.next);
        self.first = remap(self.first);
        self.last = remap(self.last);
        match &mut self.kind {
            Kind::Element(_, attributes) => {
                for attr in attributes {
                    *attr = ids[attr];
                }
            }
            Kind::Attribute(attr) => {
                attr.owner = remap(attr.owner);
                attr.id_registered = false;
            }
            _ => {}
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::DomAdopt.name(),
        |mut caller: Caller<'_, T>, target: Rooted<StructRef>, source: Rooted<StructRef>| {
            let target_handle = target.payload_field(&mut caller, doc::DOM_HANDLE_FIELD)?;
            let target_handle = target_handle
                .externref()
                .flatten()
                .context("DOM document handle")?;
            let source_handle = source.payload_field(&mut caller, doc::DOM_HANDLE_FIELD)?;
            let source_handle = source_handle
                .externref()
                .flatten()
                .context("DOM node handle")?;
            let destination = xml(&caller, target_handle)?.clone();
            let node = xml(&caller, source_handle)?.clone();
            node.adopt(&destination, |moves| {
                relocate(&mut caller, &source, &target, moves)
            })
        },
    )?;
    Ok(())
}

fn cache<T>(caller: &mut Caller<'_, T>, document: &Rooted<StructRef>) -> Result<super::GuestArray> {
    let field = document.payload_field(&mut *caller, doc::DOM_CACHE_FIELD)?;
    field
        .anyref()
        .flatten()
        .context("DOM wrapper cache")?
        .as_array(caller)?
        .context("DOM wrapper cache array")
}

fn relocate<T>(
    caller: &mut Caller<'_, T>,
    source: &Rooted<StructRef>,
    target: &Rooted<StructRef>,
    moves: &[(Id, Id)],
) -> Result<()> {
    let old_owner = source.payload_field(&mut *caller, doc::DOM_OWNER_FIELD)?;
    let old_owner = old_owner
        .anyref()
        .flatten()
        .context("source DOM document")?
        .as_struct(&*caller)?
        .context("source DOM document struct")?;
    let old_cache = cache(caller, &old_owner)?;
    let capacity = old_cache.len(&*caller)? as usize;
    let mut wrappers = Vec::new();
    let mut required = 0;
    for &(old, new) in moves {
        if old < capacity {
            let field = old_cache.get(&mut *caller, old as u32)?;
            if let Some(wrapper) = field.anyref().flatten() {
                let node = wrapper.as_struct(&*caller)?.context("cached DOM node")?;
                let new = i32::try_from(new)? as u32;
                required = required.max(new + 1);
                wrappers.push((old as u32, new, node));
            }
        }
    }
    let target_cache = cache(caller, target)?;
    let length = target_cache.len(&*caller)?;
    let target_cache = if required > length {
        let size = required.max(length.saturating_mul(2));
        let ty = target_cache.ty(&*caller)?;
        let allocator = ArrayRefPre::new(&mut *caller, ty);
        let new_cache = ArrayRef::new(&mut *caller, &allocator, &Val::AnyRef(None), size)?;
        for index in 0..length {
            let previous = target_cache.get(&mut *caller, index)?;
            new_cache.set(&mut *caller, index, previous)?;
        }
        target.set_payload_field(
            &mut *caller,
            doc::DOM_CACHE_FIELD,
            Val::AnyRef(Some(new_cache.to_anyref())),
        )?;
        new_cache
    } else {
        target_cache
    };
    for (old, new, node) in wrappers {
        node.set_payload_field(
            &mut *caller,
            doc::DOM_OWNER_FIELD,
            Val::AnyRef(Some(target.to_anyref())),
        )?;
        target_cache.set(&mut *caller, new, Val::AnyRef(Some(node.to_anyref())))?;
        old_cache.set(&mut *caller, old, Val::AnyRef(None))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{Node, parse};
    use super::*;

    #[test]
    fn failing_to_prepare_guest_wrappers_leaves_both_arenas_unchanged() {
        let source = parse(b"<root><moved><child/></moved></root>", true).unwrap();
        let target = Xml::document(Tree::new());
        let Some(Node::Xml(root)) = source.select(doc::ROOT, None, None) else {
            panic!("document root");
        };
        let Some(Node::Xml(moved)) = root.select(doc::FIRST_CHILD, None, None) else {
            panic!("node to adopt");
        };
        let Some(Node::Xml(child)) = moved.select(doc::FIRST_CHILD, None, None) else {
            panic!("child node");
        };
        let before = moved.location();
        let result = moved.adopt(&target, |_| {
            wasmtime::bail!("guest cache allocation failed")
        });
        assert!(result.is_err());
        assert!(Arc::ptr_eq(&moved.location().tree, &before.tree));
        assert_eq!(moved.location().id, before.id);
        assert!(root.select(doc::FIRST_CHILD, None, None).is_some());
        assert_eq!(target.with_tree(|_, tree| tree.nodes.len()), 1);

        assert_eq!(
            moved
                .adopt(&target, |moves| {
                    assert_eq!(moves.len(), 2);
                    Ok(())
                })
                .unwrap(),
            0
        );
        assert!(root.select(doc::FIRST_CHILD, None, None).is_none());
        assert!(moved.select(doc::PARENT, None, None).is_none());
        assert!(Arc::ptr_eq(&target.location().tree, &child.location().tree));
        let reused = source
            .create(doc::ELEMENT, Some("reuse".encode_utf16().collect()), None)
            .unwrap();
        assert_eq!(reused, before.id + 1);
        let Some(Node::Xml(selected)) = moved.select(doc::FIRST_CHILD, None, None) else {
            panic!("moved child");
        };
        assert!(Arc::ptr_eq(&selected.location, &child.location));
    }
}
