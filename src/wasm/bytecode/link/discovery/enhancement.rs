//! Index annotation filters and type edges without loading every WAR dependency.
use super::*;
use crate::java::classfile::{ANNOTATION, RuntimeAnnotation};
use cdi::Class::{BuildFieldInfo, BuildMethodInfo, FieldConfig, MethodConfig};
use discovery_vm::Target;

pub(super) struct Filter {
    subject: cdi::Class,
    types: Vec<String>,
    subtypes: bool,
    annotations: Vec<String>,
}

impl Filter {
    pub(super) fn parse(annotation: &RuntimeAnnotation, subject: cdi::Class) -> Result<Self> {
        let classes = |key: &str| -> Result<Vec<String>> {
            let Some(value) = annotation.elements.get(key) else {
                return Ok(Vec::new());
            };
            let AnnotationValue::Array(values) = value else {
                bail!("invalid @Enhancement {key}")
            };
            values
                .iter()
                .map(|v| {
                    let AnnotationValue::Class(d) = v else {
                        bail!("invalid @Enhancement {key} entry")
                    };
                    Ok(d.clone())
                })
                .collect()
        };
        let types = classes("types")?
            .into_iter()
            .filter_map(|d| d.strip_prefix('L')?.strip_suffix(';').map(str::to_owned))
            .collect();
        Ok(Self {
            subject,
            types,
            subtypes: matches!(
                annotation.elements.get("withSubtypes"),
                Some(AnnotationValue::Boolean(true))
            ),
            annotations: classes("withAnnotations")?,
        })
    }
}

struct Candidate {
    access: u16,
    annotations: Vec<String>,
    member_annotations: HashSet<String>,
    constructor_annotations: HashSet<String>,
    parent: Option<String>,
}

pub(super) fn targets<R: Read + Seek>(
    linker: &mut Linker<R>,
    filters: &[Filter],
) -> Result<Vec<Vec<(Target, bool)>>> {
    if filters.is_empty() {
        return Ok(Vec::new());
    }
    linker
        .classes
        .bean_descriptors(|unit, bytes| linker.bean_discovery.descriptor(unit, bytes))?;
    scan(linker, filters, false)
}

// Portable observers and build-compatible extensions use the same archive
// index. The deployed WAR has already parsed beans.xml when observers link.
impl<R: Read + Seek> Linker<R> {
    pub(in crate::wasm::bytecode) fn annotated_targets(
        &mut self,
        queries: Vec<(String, bool, Vec<String>)>,
    ) -> Result<BTreeMap<String, Vec<usize>>> {
        self.annotated_candidates(queries, false)
    }

    pub(in crate::wasm::bytecode) fn annotated_candidates(
        &mut self,
        queries: Vec<(String, bool, Vec<String>)>,
        include_unscanned: bool,
    ) -> Result<BTreeMap<String, Vec<usize>>> {
        let filters: Vec<_> = queries
            .into_iter()
            .map(|(root, subtypes, annotations)| Filter {
                subject: cdi::Class::ClassConfig,
                types: vec![root],
                subtypes,
                annotations,
            })
            .collect();
        let mut selected = BTreeMap::<String, Vec<usize>>::new();
        for (index, targets) in scan(self, &filters, true)?.into_iter().enumerate() {
            for (target, scanned) in targets {
                if scanned || include_unscanned {
                    selected
                        .entry(target.class.replace('.', "/"))
                        .or_default()
                        .push(index);
                }
            }
        }
        Ok(selected)
    }
}

fn scan<R: Read + Seek>(
    linker: &mut Linker<R>,
    filters: &[Filter],
    portable: bool,
) -> Result<Vec<Vec<(Target, bool)>>> {
    let markers: HashSet<_> = filters.iter().flat_map(|f| &f.annotations).collect();
    let mut candidates = BTreeMap::new();
    let mut meta = HashMap::<String, Vec<String>>::new();
    let mut stereotypes = HashSet::new();
    let mut inherited: HashSet<String> = [
        "Ljakarta/enterprise/context/Dependent;",
        "Ljakarta/enterprise/context/ApplicationScoped;",
        "Ljakarta/enterprise/context/SessionScoped;",
        "Ljakarta/enterprise/context/RequestScoped;",
        "Ljakarta/enterprise/context/ConversationScoped;",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let mut vetoed = HashSet::new();
    let children = linker.classes.bean_subtypes(|file| {
        let Ok(declared) = file.runtime_annotations(|_| true) else {
            return;
        };
        let annotations: Vec<_> = declared.into_iter().map(|a| a.descriptor).collect();
        if annotations
            .iter()
            .any(|d| d == "Ljakarta/enterprise/inject/Vetoed;")
        {
            if let Some(package) = file.name.strip_suffix("/package-info") {
                vetoed.insert(package.to_owned());
                return;
            }
        }
        if file.access & ANNOTATION != 0 {
            if annotations
                .iter()
                .any(|d| d == "Ljava/lang/annotation/Inherited;")
            {
                inherited.insert(format!("L{};", file.name));
            }
            if annotations.iter().any(|d| {
                matches!(
                    d.as_str(),
                    "Ljakarta/enterprise/inject/Stereotype;"
                        | "Ljakarta/enterprise/context/NormalScope;"
                )
            }) {
                stereotypes.insert(format!("L{};", file.name));
            }
            if portable && !markers.is_empty() {
                meta.insert(format!("L{};", file.name), annotations);
            }
            return;
        }
        if file.access & (INTERFACE | SYNTHETIC) != 0 || file.name.ends_with("/package-info") {
            return;
        }
        let mut member_annotations = HashSet::new();
        let mut constructor_annotations = HashSet::new();
        if !markers.is_empty() {
            if file
                .visit_member_annotations(|ctor, descriptor| {
                    if portable || markers.contains(&descriptor) {
                        if ctor {
                            constructor_annotations.insert(descriptor);
                        } else {
                            member_annotations.insert(descriptor);
                        }
                    }
                })
                .is_err()
            {
                return;
            }
        }
        candidates.insert(
            file.name.clone(),
            Candidate {
                access: file.access,
                annotations,
                member_annotations,
                constructor_annotations,
                parent: file.super_class.clone(),
            },
        );
    });
    let mut lists = Vec::new();
    for filter in filters {
        let mut stack = filter.types.clone();
        let mut selected = BTreeSet::new();
        // The classpath index omits edges between runtime classes, e.g.
        // HttpServlet -> GenericServlet -> Object. Every candidate is an
        // Object even if its superclass is provided by the runtime.
        if filter.subtypes && stack.iter().any(|root| root == "java/lang/Object") {
            selected.extend(candidates.keys().cloned());
            stack.clear();
        }
        while let Some(name) = stack.pop() {
            if selected.insert(name.clone())
                && filter.subtypes
                && let Some(sub) = children.get(&name)
            {
                stack.extend(sub.iter().cloned());
            }
        }
        let mut list = Vec::new();
        for name in selected {
            let Some(candidate) = candidates.get(&name) else {
                continue;
            };
            if name
                .rsplit_once('/')
                .is_some_and(|(pkg, _)| vetoed.contains(pkg))
            {
                continue;
            }
            if candidate
                .annotations
                .iter()
                .any(|a| a == "Ljakarta/enterprise/inject/Vetoed;")
            {
                continue;
            }
            // CDI selects the bean first. A superclass contributes members even
            // when it is not itself a bean in the current archive.
            let mut hierarchy = vec![name.as_str()];
            let mut declared = candidate.annotations.clone();
            let mut parent = candidate.parent.as_deref();
            let mut seen = HashSet::from([name.as_str()]);
            while let Some(base_name) = parent {
                let Some(base) = candidates.get(base_name) else {
                    break;
                };
                ensure!(
                    seen.insert(base_name),
                    "cyclic CDI enhancement hierarchy for {name}"
                );
                hierarchy.push(base_name);
                declared.extend(
                    base.annotations
                        .iter()
                        .filter(|a| inherited.contains(*a))
                        .cloned(),
                );
                parent = base.parent.as_deref();
            }
            if !filter.annotations.is_empty() {
                let matches = |d: &String| {
                    filter.annotations.contains(d)
                        || meta.get(d).is_some_and(|annotations| {
                            annotations.iter().any(|a| filter.annotations.contains(a))
                        })
                };
                if !declared.iter().any(matches)
                    && !candidate.constructor_annotations.iter().any(matches)
                    && !hierarchy
                        .iter()
                        .any(|&owner| candidates[owner].member_annotations.iter().any(matches))
                {
                    continue;
                }
            }
            let has_stereotype = declared.iter().any(|a| stereotypes.contains(a));
            let unit = linker.classes.class_source_unit(&name);
            let scanned = linker
                .bean_discovery
                .scan_candidate(unit, &declared, has_stereotype);
            let class = name.replace('/', ".");
            let method = match filter.subject {
                MethodConfig | BuildMethodInfo => true,
                FieldConfig | BuildFieldInfo => false,
                _ => {
                    list.push((
                        Target {
                            declaring: class.clone(),
                            declaring_access: candidate.access & !0x20,
                            class,
                            member: None,
                            parameters: Vec::new(),
                            access: candidate.access & !0x20,
                        },
                        scanned,
                    ));
                    continue;
                }
            };
            // Keep overridden methods and hidden fields distinct for callbacks.
            // Injection suppresses overridden initializers separately.
            for owner in hierarchy {
                let declaring = owner.replace('/', ".");
                let declaring_access = candidates[owner].access & !0x20;
                let file = linker
                    .classes
                    .bean_file(owner)
                    .context("missing CDI enhancement target")?;
                if method {
                    for m in &file.methods {
                        if m.name == "<clinit>"
                            || (m.name == CONSTRUCTOR && owner != name)
                            || m.access & SYNTHETIC != 0
                        {
                            continue;
                        }
                        let arity = crate::java::classfile::signatures::method(&m.descriptor)
                            .context("invalid CDI method descriptor")?
                            .formals
                            .len();
                        let metadata = file
                            .method_parameters(&m.name, &m.descriptor, arity)
                            .map_err(|error| {
                                anyhow::anyhow!(
                                    "{}.{}: {}",
                                    class,
                                    m.name,
                                    String::from_utf16_lossy(&error)
                                )
                            })?;
                        let parameters = (0..arity)
                            .map(|index| {
                                metadata
                                    .as_ref()
                                    .and_then(|entries| entries.get(index))
                                    .and_then(|entry| entry.name.as_deref())
                                    .map(String::from_utf16_lossy)
                                    .unwrap_or_else(|| format!("arg{index}"))
                            })
                            .collect();
                        list.push((
                            Target {
                                class: class.clone(),
                                declaring: declaring.clone(),
                                declaring_access,
                                member: Some((m.name.clone(), m.descriptor.clone())),
                                access: m.access,
                                parameters,
                            },
                            scanned,
                        ));
                    }
                } else {
                    for f in &file.fields {
                        if f.access & SYNTHETIC != 0 {
                            continue;
                        }
                        list.push((
                            Target {
                                class: class.clone(),
                                declaring: declaring.clone(),
                                declaring_access,
                                member: Some((f.name.clone(), f.descriptor.clone())),
                                access: f.access,
                                parameters: Vec::new(),
                            },
                            scanned,
                        ));
                    }
                }
            }
        }
        lists.push(list);
    }
    Ok(lists)
}
