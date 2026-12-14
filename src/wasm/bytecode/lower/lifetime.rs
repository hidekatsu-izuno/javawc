//! Optional allocation diagnostics for the synchronous bytecode compiler.
//! Only compiler metadata is recorded. No guest references or counters
//! are added to the compiled application.
use super::*;
use serde::Serialize;
use std::cell::RefCell;

thread_local! {
    static ACTIVE: RefCell<Option<Vec<Method>>> = const { RefCell::new(None) };
}

#[derive(Serialize)]
pub struct Report {
    version: u32,
    methods: Vec<Method>,
}

#[derive(Serialize)]
struct Method {
    class: String,
    method: String,
    descriptor: String,
    source: Option<String>,
    sites: BTreeMap<usize, Site>,
}

#[derive(Serialize)]
pub(super) struct Site {
    line: Option<u16>,
    allocated_type: String,
    pub decision: &'static str,
    pub reason: Option<&'static str>,
    pub last_scalar_use: Option<usize>,
    pub materialize_at: Option<usize>,
    pub reference_uses: Vec<usize>,
    pub fields: Vec<String>,
    pub indices: BTreeSet<i32>,
    pub max_live_objects: Option<u32>,
}

/// Collect decisions for one synchronous compilation, restoring an outer
/// collector even if the supplied compilation fails or unwinds.
pub fn collect<T>(compile: impl FnOnce() -> T) -> (T, Report) {
    struct Restore(Option<Vec<Method>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            ACTIVE.set(self.0.take());
        }
    }
    let _restore = Restore(ACTIVE.replace(Some(Vec::new())));
    let output = compile();
    let mut methods = ACTIVE.take().unwrap();
    methods.sort_by(|a, b| {
        (&a.class, &a.method, &a.descriptor).cmp(&(&b.class, &b.method, &b.descriptor))
    });
    (
        output,
        Report {
            version: 1,
            methods,
        },
    )
}

#[derive(Default)]
pub(super) struct Analysis(Option<BTreeMap<usize, Site>>);

impl Analysis {
    pub(super) fn start(code: &Code, ops: &[(usize, Op)], expanded: bool) -> Self {
        if expanded || !ACTIVE.with_borrow(Option::is_some) {
            return Self::default();
        }
        let mut sites = BTreeMap::new();
        for (pc, op) in ops {
            let (name, reason) = match op {
                Op::New { name, .. } => (name.clone(), "constructor or uses not proven scalar"),
                Op::NewArray(name) => {
                    (name.clone(), "array length, index or uses not proven local")
                }
                Op::NewReferenceArray { component, .. } => (
                    arrays::reference_descriptor(component),
                    "reference array requires normal storage",
                ),
                _ => continue,
            };
            let line = code
                .lines
                .partition_point(|(start, _)| start <= pc)
                .checked_sub(1)
                .map(|i| code.lines[i].1);
            sites.insert(
                *pc,
                Site {
                    line,
                    allocated_type: name,
                    decision: "wasm_gc",
                    reason: Some(if !code.handlers.is_empty() {
                        "exception handler in method"
                    } else {
                        reason
                    }),
                    last_scalar_use: None,
                    materialize_at: None,
                    reference_uses: Vec::new(),
                    fields: Vec::new(),
                    indices: BTreeSet::new(),
                    max_live_objects: None,
                },
            );
        }
        Self(Some(sites))
    }

    pub(super) fn get(&mut self, pc: usize) -> Option<&mut Site> {
        self.0.as_mut()?.get_mut(&pc)
    }

    pub(super) fn finish(self, file: &ClassFile, method: &MethodRef) {
        if let Some(sites) = self.0
            && !sites.is_empty()
        {
            ACTIVE.with_borrow_mut(|active| {
                active.as_mut().unwrap().push(Method {
                    class: file.name.clone(),
                    method: method.name.clone(),
                    descriptor: method.descriptor.clone(),
                    source: file.source_file.clone(),
                    sites,
                })
            });
        }
    }
}

impl Site {
    pub(super) fn scalar(&mut self, decision: &'static str, last: usize) {
        self.decision = decision;
        self.reason = None;
        self.last_scalar_use = Some(last);
        self.max_live_objects = Some(0);
    }
}
