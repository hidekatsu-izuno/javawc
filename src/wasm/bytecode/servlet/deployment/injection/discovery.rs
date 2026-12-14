//! CDI Lite discovery is controlled per classpath entry. A descriptor never
//! selects alternatives or enables interceptors in this profile.
use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub(in crate::wasm::bytecode) struct Discovery {
    pub(super) observers: Vec<MethodRef>,
    pub(super) observer_plan: Option<std::rc::Rc<[event::Observer]>>,
    pub(super) observer_presence: std::collections::HashMap<u32, Vec<W<'static>>>,
    pub(super) cleanup_methods: Vec<MethodRef>,
    pub(super) disposers: std::collections::HashMap<MethodRef, MethodRef>,
    pub(super) producers: Vec<MethodRef>,
    pub(super) decorators: Vec<String>,
    pub(super) xml_decorators: std::collections::HashMap<usize, Vec<String>>,
    active: bool,
    excluded: HashSet<usize>,
}

impl Discovery {
    pub(in crate::wasm::bytecode) fn descriptor(
        &mut self,
        unit: usize,
        bytes: &[u8],
    ) -> Result<()> {
        self.active = true;
        let text = std::str::from_utf8(bytes)?.trim_start_matches('\u{feff}');
        if text.trim().is_empty() {
            return Ok(());
        }
        let document = crate::wasm::deployment_xml::Document::parse(text)?;
        let root = document.root_element();
        ensure!(root.has_tag_name("beans"), "expected a beans root element");
        match root
            .view()
            .get_attribute("bean-discovery-mode")
            .as_deref()
            .unwrap_or("annotated")
            .trim()
        {
            "annotated" => {}
            "none" => {
                self.excluded.insert(unit);
            }
            "all" => bail!("CDI Lite does not support bean-discovery-mode=all"),
            mode => bail!("invalid bean-discovery-mode {mode}"),
        }
        if !self.excluded.contains(&unit) {
            for group in root.children().filter(|n| n.has_tag_name("decorators")) {
                let ordered = self.xml_decorators.entry(unit).or_default();
                for node in group.children().filter(|n| n.has_tag_name("class")) {
                    let name = node
                        .view()
                        .get_content()
                        .unwrap_or_default()
                        .trim()
                        .replace('.', "/");
                    ensure!(
                        !name.is_empty() && !ordered.contains(&name),
                        "missing or duplicate decorator in beans.xml: {name}"
                    );
                    ordered.push(name);
                }
            }
        }
        Ok(())
    }

    // Retain standalone Jakarta Inject support for applications without CDI.
    pub(super) fn observe(&mut self, file: &crate::java::classfile::ClassFile) {
        if file
            .runtime_annotations(|d| d == decorator::DECORATOR)
            .is_ok_and(|a| !a.is_empty())
        {
            self.active = true;
            self.decorators.push(file.name.clone());
            return;
        }
        for marker in [event::SYNC, event::ASYNC] {
            if let Ok(methods) = file.methods_with_parameter_annotation(marker) {
                self.active |= !methods.is_empty();
                self.observers.extend(methods);
            }
        }
        if let Ok(methods) = file.methods_with_parameter_annotation(disposer::DISPOSES) {
            self.cleanup_methods.extend(methods);
        }
        if let Ok(members) = file.annotated_members("Ljakarta/enterprise/inject/Produces;") {
            self.active |= !members.is_empty();
            self.producers.extend(members);
        }
        if !self.active {
            self.active = file
                .runtime_annotations(|d| {
                    d.starts_with("Ljakarta/enterprise/context/")
                        || matches!(
                            d,
                            "Ljakarta/enterprise/inject/Model;"
                                | "Ljakarta/enterprise/inject/Stereotype;"
                                | "Ljakarta/enterprise/inject/Alternative;"
                        )
                })
                .is_ok_and(|annotations| !annotations.is_empty());
        }
    }

    pub(super) fn excluded(&self, unit: Option<usize>) -> bool {
        unit.is_some_and(|u| self.excluded.contains(&u))
    }

    pub(super) fn accepts<R: Read + Seek>(
        &self,
        class: u32,
        annotations: &[RuntimeAnnotation],
        meta: &[RuntimeAnnotation],
        linker: &Linker<R>,
    ) -> Result<bool> {
        if annotations
            .iter()
            .any(|a| a.descriptor == decorator::DECORATOR)
        {
            return Ok(false);
        }
        if !self.active {
            return Ok(true);
        }
        let Some(file) = linker.classes.file(class) else {
            return Ok(false);
        };
        let mut constructible = false;
        for m in file.methods.iter().filter(|m| m.name == CONSTRUCTOR) {
            if m.descriptor == "()V"
                || injected(&file.runtime_member_annotations(&m.name, &m.descriptor, false)?)
            {
                constructible = true;
                break;
            }
        }
        if !constructible {
            return Ok(false);
        }
        if !meta.is_empty() || annotations.iter().any(|a| defining(&a.descriptor)) {
            return Ok(true);
        }
        // A supported CDI scope is inherited, but @Singleton alone does not
        // define a bean in an annotated archive.
        let mut parent = linker.classes.parent(class);
        while let Some(owner) = parent {
            let Some(base) = linker.classes.file(owner) else {
                break;
            };
            if !base.runtime_annotations(defining)?.is_empty() {
                return Ok(true);
            }
            parent = linker.classes.parent(owner);
        }
        Ok(false)
    }
}

fn defining(descriptor: &str) -> bool {
    matches!(
        BeanScope::from_descriptor(descriptor),
        Some(
            BeanScope::Dependent
                | BeanScope::Application
                | BeanScope::Request
                | BeanScope::Session
                | BeanScope::Conversation
        )
    )
}
