use std::sync::Arc;

use super::{DomResult, Entry, Id, Kind, Tree, Xml, doc};

enum Link {
    Root,
    Child(usize),
    Attribute(usize),
}

struct Record {
    kind: Kind,
    link: Link,
}

impl Xml {
    pub(super) fn copy(&self, target: Option<&Self>, deep: bool) -> DomResult<Self> {
        let (is_document, records) = self.with_tree(|at, source| {
            let is_document = source.nodes[at.id].code() == doc::DOCUMENT;
            if is_document && target.is_some() {
                return Err(doc::DOM_NOT_SUPPORTED_ERR);
            }
            Ok((
                is_document,
                source.snapshot(at.id, deep, target.is_none() && !is_document),
            ))
        })?;
        if is_document {
            let mut tree = Tree::new();
            tree.restore(records, true);
            return Ok(Self::document(tree));
        }
        Ok(target.unwrap_or(self).with_tree(|at, tree| {
            let id = tree.restore(records, false);
            tree.handle(&at.tree, id)
        }))
    }

    pub(super) fn transform_copy(
        &self,
        target: &Self,
        next: Option<&Self>,
        new_document: bool,
    ) -> DomResult<()> {
        let (metadata, snapshots) = self.with_tree(|at, source| {
            let is_document = source.nodes[at.id].code() == doc::DOCUMENT;
            let snapshots = if is_document {
                source
                    .children(at.id)
                    .map(|id| source.snapshot(id, true, true))
                    .collect()
            } else {
                vec![source.snapshot(at.id, true, true)]
            };
            (is_document.then(|| source.metadata.clone()), snapshots)
        });
        target.with_tree(|at, tree| {
            let before = if let Some(next) = next {
                let location = next.location();
                if !Arc::ptr_eq(&location.tree, &at.tree) || !next.at_location(&location, tree) {
                    return Err(doc::DOM_NOT_FOUND_ERR);
                }
                Some(location.id)
            } else {
                None
            };
            let fragment = tree.add(Kind::Fragment);
            for snapshot in snapshots {
                let node = tree.restore(snapshot, false);
                if let Err(error) = tree.mutate(fragment, doc::DOM_APPEND, node, None) {
                    tree.discard(node);
                    tree.discard(fragment);
                    return Err(error);
                }
                if matches!(tree.nodes[node].kind, Kind::Fragment) {
                    tree.discard(node);
                }
            }
            let result = tree.mutate(at.id, doc::DOM_INSERT, fragment, before);
            tree.discard(fragment);
            if result.is_ok()
                && new_document
                && let Some(metadata) = metadata
            {
                tree.metadata = metadata;
            }
            result
        })
    }
}

impl Tree {
    // Temporary subtrees have no published handles, so their slots can be reused.
    pub(super) fn discard(&mut self, root: Id) {
        self.unlink(root);
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            pending.extend(self.children(node));
            pending.extend_from_slice(self.nodes[node].attributes());
            self.nodes[node] = Entry::new(Kind::Vacant);
            self.free.push(node);
        }
    }

    fn snapshot(&self, root: Id, deep: bool, retain_ids: bool) -> Vec<Record> {
        let mut records = Vec::new();
        let mut pending = vec![(root, Link::Root)];
        while let Some((id, link)) = pending.pop() {
            let entry = &self.nodes[id];
            let index = records.len();
            let kind = match &entry.kind {
                Kind::Vacant => unreachable!("vacant DOM node"),
                Kind::Document => Kind::Document,
                Kind::Fragment => Kind::Fragment,
                Kind::Element(name, attributes) => {
                    pending.extend(
                        entry
                            .attributes()
                            .iter()
                            .rev()
                            .map(|&id| (id, Link::Attribute(index))),
                    );
                    let capacity = attributes
                        .len()
                        .max(usize::from(attributes.capacity() != 0));
                    Kind::Element(name.clone(), Vec::with_capacity(capacity))
                }
                Kind::Attribute(attr) => Kind::Attribute(attr.detached_copy(retain_ids)),
                Kind::Characters(kind, data) => Kind::Characters(*kind, data.clone()),
                Kind::Instruction(target, data) => {
                    Kind::Instruction(Arc::clone(target), data.clone())
                }
            };
            // A shallow copy includes the element's attributes and their value nodes.
            if deep || entry.code() == doc::XML_ATTRIBUTE {
                let mut child = entry.last;
                while let Some(id) = child {
                    pending.push((id, Link::Child(index)));
                    child = self.nodes[id].previous;
                }
            }
            records.push(Record { kind, link });
        }
        records
    }

    fn restore(&mut self, records: Vec<Record>, document: bool) -> Id {
        let mut nodes = Vec::with_capacity(records.len());
        self.nodes.reserve(
            records
                .len()
                .saturating_sub(self.free.len() + usize::from(document)),
        );
        for Record { kind, link } in records {
            if matches!(kind, Kind::Document) {
                debug_assert!(document && matches!(link, Link::Root));
                nodes.push(0);
                continue;
            }
            let id = self.add(kind);
            match link {
                Link::Root => {}
                Link::Child(parent) => self.insert(nodes[parent], id, None),
                Link::Attribute(element) => self.append_copied_attribute(nodes[element], id),
            }
            nodes.push(id);
        }
        nodes[0]
    }
}
