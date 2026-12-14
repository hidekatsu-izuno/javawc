//! Range boundaries count UTF-16 units in character data and child nodes
//! elsewhere. A boundary after the last child is outside the entire subtree.
use super::*;

impl Tree {
    fn after_subtree(&self, mut id: Id) -> Option<Id> {
        loop {
            let node = &self.nodes[id];
            if let Some(next) = node.next {
                return Some(next);
            }
            id = node.parent?;
        }
    }

    fn boundary(&self, id: Id, offset: usize) -> (Option<Id>, usize) {
        let node = &self.nodes[id];
        if node.value().is_some() {
            (Some(id), offset)
        } else {
            (
                self.children(id)
                    .nth(offset)
                    .or_else(|| self.after_subtree(id)),
                0,
            )
        }
    }

    fn range_text(&self, start: (Id, usize), end: (Id, usize)) -> Vec<u16> {
        let (mut cursor, mut from) = self.boundary(start.0, start.1);
        let (stop, to) = self.boundary(end.0, end.1);
        let mut text = Vec::new();
        while let Some(id) = cursor {
            let node = &self.nodes[id];
            if matches!(node.code(), doc::XML_TEXT_NODE | doc::XML_CDATA) {
                let value = node.value().expect("text node");
                let until = if cursor == stop {
                    to.min(value.len())
                } else {
                    value.len()
                };
                if from < until {
                    text.extend_from_slice(&value[from..until]);
                }
            }
            if cursor == stop {
                break;
            }
            from = 0;
            cursor = node.first.or_else(|| self.after_subtree(id));
        }
        text
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::DomRangeText.name(),
        |mut caller: Caller<'_, T>,
         start: Handle,
         from: i32,
         end: Handle,
         to: i32,
         template: GuestArray| {
            let a = xml(&caller, &start)?.location();
            let b = xml(&caller, &end)?.location();
            let result = if Arc::ptr_eq(&a.tree, &b.tree) {
                a.tree
                    .lock()
                    .expect("DOM tree")
                    .range_text((a.id, from as usize), (b.id, to as usize))
            } else {
                Vec::new()
            };
            char_array(&mut caller, &template, result.into_iter())
        },
    )?;
    Ok(())
}
