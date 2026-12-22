//! WAR-local JNDI lookups. Only a deployment with entries needs this receiver.
use super::super::{
    documents::nonnull, naming::Class as Naming, servlet::deployment::injection::resource,
};
use super::*;
use wasm_encoder::HeapType;

fn context<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    if let Some(class) = l.bean_discovery.naming_context {
        return Ok(class);
    }
    let parent = l.builtin_instance(B(Initial));
    let class = l.classes.define_hidden_subclass(parent, "Environment", 1);
    l.reflect_allocate(class)?;
    l.bean_discovery.naming_context = Some(class);
    Ok(class)
}

// Called only when no URL provider claimed the scheme. Leave other names
// and explicit initial contexts to their normal resolution path.
pub(super) fn fallback<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let child = context(l)?;
    field(class, 2, 0, c);
    c.push(W::BrIf(0));
    let equals = call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    let starts = call(Builtin::String, "startsWith", "(Ljava/lang/String;)Z", l)?;
    c.extend([
        W::LocalGet(1),
        W::Call(word("java:comp", l)),
        W::Call(equals),
        W::LocalGet(1),
        W::Call(word("java:comp/env", l)),
        W::Call(equals),
        W::I32Or,
        W::LocalGet(1),
        W::Call(word("java:comp/env/", l)),
        W::Call(starts),
        W::I32Or,
    ]);
    for prefix in ["java:app", "java:module", "java:global"] {
        let path = format!("{prefix}/");
        if l.bean_discovery
            .environment
            .entries
            .keys()
            .any(|k| k.starts_with(&path))
        {
            c.extend([
                W::LocalGet(1),
                W::Call(word(prefix, l)),
                W::Call(equals),
                W::I32Or,
                W::LocalGet(1),
                W::Call(word(&path, l)),
                W::Call(starts),
                W::I32Or,
            ]);
        }
    }
    c.extend([W::If(E), W::StructNewDefault(child), W::Return, W::End]);
    Ok(())
}

pub(super) fn dispatch<R: Read + Seek>(
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if l.bean_discovery.environment.entries.is_empty() {
        return Ok(vec![]);
    }
    let child = context(l)?;
    let slot = l.classes.field_index(child, 0);
    let mut locals = vec![];
    c.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(child)),
        W::If(E),
    ]);
    match name {
        "lookup" | "lookupLink" if name == "lookupLink" || desc.starts_with("(Ljavax/") => {
            nonnull(1, l, c);
            c.extend([W::LocalGet(0), W::LocalGet(1)]);
            if desc.starts_with("(Ljavax/") {
                c.push(W::Call(call(
                    Builtin::Object,
                    "toString",
                    "()Ljava/lang/String;",
                    l,
                )?));
            }
            c.extend([
                W::Call(context_call(
                    "lookup",
                    "(Ljava/lang/String;)Ljava/lang/Object;",
                    l,
                )?),
                W::Return,
            ]);
        }
        "lookup" => {
            nonnull(1, l, c);
            locals.extend([PAYLOAD, ValType::I32]);
            field(child, slot, 0, c);
            c.extend([
                W::LocalTee(2),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(1),
                W::Call(call(Builtin::String, "isEmpty", "()Z", l)?),
                W::If(E),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(call(
                    Builtin::String,
                    "concat",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(1),
                W::End,
            ]);
            let paths = bindings(l);
            let mut entries = paths.into_iter().collect::<Vec<_>>();
            // String.compareTo orders UTF-16 units, even for supplementary names.
            entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            let compare = call(Builtin::String, "compareTo", "(Ljava/lang/String;)I", l)?;
            search(&entries, child, slot, compare, l, c)?;
            throw(Builtin::Naming(Naming::NameNotFoundException), l, c);
        }
        "list" | "listBindings" => {
            nonnull(1, l, c);
            if desc.starts_with("(Ljavax/") {
                c.extend([
                    W::LocalGet(1),
                    W::Call(call(
                        Builtin::Object,
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    W::LocalSet(1),
                ]);
            }
            if name == "listBindings" || desc.starts_with("(Ljavax/") {
                // The two overloads and listBindings share one directory index.
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(context_call(
                        "list",
                        "(Ljava/lang/String;)Ljavax/naming/NamingEnumeration;",
                        l,
                    )?),
                ]);
                if name == "listBindings" {
                    let cursor = l.builtin_instance(CURSOR);
                    c.extend([
                        W::LocalTee(0),
                        cast(cursor),
                        W::I32Const(super::super::jndidir::BINDINGS),
                        W::StructSet {
                            struct_type_index: cursor,
                            field_index: 2,
                        },
                        W::LocalGet(0),
                    ]);
                }
                c.push(W::Return);
            } else {
                locals.push(PAYLOAD);
                listing(child, slot, l, c)?;
            }
        }
        "close" => c.push(W::Return),
        _ => throw(
            Builtin::Naming(Naming::OperationNotSupportedException),
            l,
            c,
        ),
    }
    c.push(W::End);
    Ok(locals)
}

type Binding = (String, Option<(String, resource::Binding)>);

// Emit balanced comparisons so the number of probes grows logarithmically.
// Only the selected entry can initialize an application enum.
fn search<R: Read + Seek>(
    items: &[Binding],
    child: u32,
    slot: u32,
    compare: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if items.is_empty() {
        return Ok(());
    }
    let mid = items.len() / 2;
    let (path, binding) = &items[mid];
    c.extend([
        W::LocalGet(1),
        W::Call(word(path, l)),
        W::Call(compare),
        W::LocalTee(3),
        W::I32Eqz,
        W::If(E),
    ]);
    if let Some((ty, value)) = binding {
        let owner = l.classes.load(ty)?;
        c.extend(resource::emit_binding(owner, path, ty.clone(), value, l)?);
    } else {
        c.extend([
            W::StructNewDefault(child),
            W::LocalTee(2),
            cast(child),
            W::Call(word(&format!("{path}/"), l)),
            W::StructSet {
                struct_type_index: child,
                field_index: slot,
            },
            W::LocalGet(2),
        ]);
    }
    c.extend([W::Return, W::End]);
    if mid > 0 {
        c.extend([W::LocalGet(3), W::I32Const(0), W::I32LtS, W::If(E)]);
        search(&items[..mid], child, slot, compare, l, c)?;
        c.push(W::Else);
        search(&items[mid + 1..], child, slot, compare, l, c)?;
        c.push(W::End);
    }
    Ok(())
}

const CURSOR: Builtin = Builtin::JndiDir(super::super::jndidir::Class::Cursor);

fn bindings<R: Read + Seek>(
    l: &Linker<R>,
) -> std::collections::BTreeMap<String, Option<(String, resource::Binding)>> {
    let mut paths = std::collections::BTreeMap::new();
    for key in l.bean_discovery.environment.entries.keys() {
        let Some((Some(ty), value)) = resource::resolve(&l.bean_discovery.environment, key) else {
            continue;
        };
        let path = if key.starts_with("java:") {
            key.clone()
        } else {
            format!("java:comp/env/{key}")
        };
        for (end, _) in path.match_indices('/') {
            paths.entry(path[..end].to_owned()).or_insert(None);
        }
        paths.insert(path, Some((ty, value)));
    }

    paths
}

fn listing<R: Read + Seek>(
    child: u32,
    slot: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Resolve the supplied path exactly once. A leaf exists, but cannot be listed.
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(context_call(
            "lookup",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(0),
        W::RefTestNonNull(HeapType::Concrete(child)),
        W::I32Eqz,
        W::If(E),
    ]);
    throw(Builtin::Naming(Naming::NotContextException), l, c);
    c.push(W::End);
    field(child, slot, 0, c);
    c.push(W::LocalSet(1));

    let vector = Builtin::by_name("java/util/Vector").unwrap();
    let id = l.builtin_instance(vector);
    let init = constructor(id, vector.name(), l)?;
    let add = call(vector, "add", "(Ljava/lang/Object;)Z", l)?;
    let pair = l.builtin_instance(Builtin::Naming(Naming::NameClassPair));
    let equals = call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
    // Element zero retains the source context for lazy listBindings.next().
    c.extend([
        W::StructNewDefault(id),
        W::LocalTee(2),
        W::Call(init),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(add),
        W::Drop,
    ]);
    let mut directories = std::collections::BTreeMap::<String, Vec<_>>::new();
    for (path, binding) in bindings(l) {
        let Some((dir, name)) = path.rsplit_once('/') else {
            continue;
        };
        let ty = binding.map_or_else(
            || "javax.naming.Context".to_owned(),
            |(ty, _)| ty.replace('/', "."),
        );
        directories
            .entry(format!("{dir}/"))
            .or_default()
            .push((name.to_owned(), ty));
    }
    c.push(W::Block(E));
    for (dir, members) in directories {
        c.extend([
            W::Call(word(&dir, l)),
            W::LocalGet(1),
            W::Call(equals),
            W::If(E),
        ]);
        for (name, ty) in members {
            c.extend([
                W::LocalGet(2),
                W::Call(word(&name, l)),
                W::Call(word(&ty, l)),
                NIL,
                W::I32Const(1),
                W::StructNew(pair),
                W::Call(add),
                W::Drop,
            ]);
        }
        c.extend([W::Br(1), W::End]);
    }
    c.extend([
        W::End,
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Const(0),
        W::StructNew(l.builtin_instance(CURSOR)),
        W::Return,
    ]);
    Ok(())
}
