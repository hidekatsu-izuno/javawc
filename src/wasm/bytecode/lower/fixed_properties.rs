//! Fold private, read-once Properties loaded from the defining JAR.
//! The class verifier has already checked the original instructions.
use super::*;
use crate::java::{classfile::Number, properties::Lines};

const PROPERTIES: &str = "java/util/Properties";
type Insn = (usize, Op);

fn virtual_call(op: &Op, class: &str, name: &str, desc: &str) -> bool {
    matches!(op, Op::Call { kind: CallKind::Virtual, interface: false, method, .. }
        if method.class == class && method.name == name && method.descriptor == desc)
}

fn load(op: &Op, slot: u16) -> bool {
    matches!(op, Op::Load(Value::Ref(_), i) if *i == slot)
}

fn null_branch(op: &Op, dest: usize) -> bool {
    matches!(op, Op::Branch { comparison: Comparison::Reference { equal: true, unary: true }, target } if *target == dest)
}

// javac's try (InputStream in = ...){ p.load(in); }. All the handler
// instructions and both edges to the continuation must match exactly.
fn cleanup(ops: &[Insn], method: &Code, slot: u16) -> Option<u16> {
    let [body, cleanup] = method.handlers.as_slice() else {
        return None;
    };
    let [
        (_, Op::Store(Value::Ref(_), input)),
        (start, receiver),
        (_, stream),
        (_, read),
        (end, test),
        (_, skip),
        (_, normal),
        (_, close),
        (_, Op::Jump(done)),
        (handler, Op::Store(Value::Ref(_), primary)),
        (_, retry),
        (_, skip_retry),
        (from, exceptional),
        (_, close_again),
        (to, Op::Jump(resume)),
        (caught, Op::Store(Value::Ref(_), secondary)),
        (_, cause),
        (_, suppressed),
        (_, add),
        (rethrow, thrown),
        (_, Op::Throw),
        (next, _),
        ..,
    ] = ops
    else {
        return None;
    };
    if slot == *input
        || !load(receiver, slot)
        || !load(stream, *input)
        || !is_load(read)
        || ![test, normal, retry, exceptional]
            .into_iter()
            .all(|op| load(op, *input))
        || !null_branch(skip, *next)
        || done != next
        || !null_branch(skip_retry, *rethrow)
        || ![close, close_again]
            .into_iter()
            .all(|op| virtual_call(op, "java/io/InputStream", "close", "()V"))
        || primary == input
        || primary == secondary
        || !load(cause, *primary)
        || !load(suppressed, *secondary)
        || !virtual_call(
            add,
            "java/lang/Throwable",
            "addSuppressed",
            "(Ljava/lang/Throwable;)V",
        )
        || resume != rethrow
        || !load(thrown, *primary)
        || body.class.as_deref() != Some("java/lang/Throwable")
        || cleanup.class != body.class
        || (body.start, body.end, body.target) != (*start, *end, *handler)
        || (cleanup.start, cleanup.end, cleanup.target) != (*from, *to, *caught)
    {
        return None;
    }
    Some(*input)
}

fn is_load(op: &Op) -> bool {
    virtual_call(op, PROPERTIES, "load", "(Ljava/io/InputStream;)V")
}

fn values<R: Read + Seek>(
    owner: u32,
    path: &[u16],
    link: &mut Linker<R>,
) -> Option<(Vec<crate::java::properties::Entry>, usize)> {
    let classes = &mut link.classes;
    if crate::wasm::split::enabled()
        || classes.defined_identity(owner).is_some()
        || classes.archive_unit(owner) != Some(0)
        || classes.separate_application_loader()
        || !classes.archive_modules().is_empty()
        || !classes.archive_linkage_enabled()
    {
        return None;
    }
    let path = String::from_utf16(path).ok()?;
    let name = if let Some(root) = path.strip_prefix('/') {
        root.to_owned()
    } else if let Some((package, _)) = classes.name(owner).rsplit_once('/') {
        format!("{package}/{path}")
    } else {
        path
    };
    if !name.ends_with(".properties")
        || name.split('/').any(|s| matches!(s, "" | "." | ".."))
        || name.contains(['#', '?', '%', '\\', '\0'])
    {
        return None;
    }
    let names = classes.resource_names();
    let matches = names.get(&name.encode_utf16().collect::<Vec<_>>())?;
    let [entry] = matches.entries.as_slice() else {
        return None;
    };
    if matches.system_count != 1
        || entry.directory_alias
        || entry.malformed_jar_url
        || entry.directory_listing
        || classes.resource_in_named_module(*entry)
    {
        return None;
    }
    let (bytes, _, member, origin) = classes.read_resource(*entry).ok()?;
    if origin.is_some() || member != name {
        return None;
    }
    // Properties.load(InputStream) always decodes ISO-8859-1, even on JDK 9+.
    let units: Vec<_> = bytes.into_iter().map(u16::from).collect();
    let (pairs, malformed) = Lines::new(classes.target_release() >= 11).feed(&units, true);
    if malformed {
        return None;
    }
    Some((pairs, units.len()))
}

fn primitive(op: &Op, value: &[u16]) -> Option<Number> {
    if virtual_call(op, "java/lang/String", "length", "()I") {
        return Some(Number::Int(i32::try_from(value.len()).ok()?));
    }
    let Op::Call {
        kind: CallKind::Static,
        method,
        interface: false,
        ..
    } = op
    else {
        return None;
    };
    let text = String::from_utf16(value).ok()?;
    if !text.is_ascii() {
        return None;
    }
    match (
        method.class.as_str(),
        method.name.as_str(),
        method.descriptor.as_str(),
    ) {
        ("java/lang/Integer", "parseInt", "(Ljava/lang/String;)I") => {
            Some(Number::Int(text.parse().ok()?))
        }
        ("java/lang/Long", "parseLong", "(Ljava/lang/String;)J") => {
            Some(Number::Long(text.parse().ok()?))
        }
        ("java/lang/Boolean", "parseBoolean", "(Ljava/lang/String;)Z") => {
            Some(Number::Int(i32::from(text.eq_ignore_ascii_case("true"))))
        }
        _ => None,
    }
}

pub(super) struct Plan {
    pub helper: Option<(usize, Action)>,
}

pub(super) enum Action {
    Lookup(u32),
    Load(u32),
}

// A caller-owned dictionary may already be shared. Preserve the normal
// virtual call (including stream construction) for null and subclasses.
pub(super) fn shared<R: Read + Seek>(
    owner: u32,
    ops: &[Insn],
    link: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Option<()> {
    let [
        (_, receiver),
        (_, Op::ClassLiteral { name: anchor, .. }),
        (_, Op::String(path)),
        (_, open),
        (_, read),
        (_, Op::Return(None)),
    ] = ops
    else {
        return None;
    };
    if !load(receiver, 0)
        || !is_load(read)
        || anchor != link.classes.name(owner)
        || !virtual_call(
            open,
            "java/lang/Class",
            "getResourceAsStream",
            "(Ljava/lang/String;)Ljava/io/InputStream;",
        )
    {
        return None;
    }
    let (entries, size) = values(owner, path, link)?;
    let data = crate::java::properties::pack_entries(entries, size)?;
    let class = link.classes.load_builtin(Builtin::Collections(
        crate::wasm::bytecode::collections::Class::Properties,
    ));
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(link.object_class_function()),
        W::Call(link.class_mirror(class).1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(link.shared_properties_load(data)),
        W::Return,
        W::End,
        W::End,
    ]);
    Some(())
}

pub(super) fn fold<R: Read + Seek>(
    owner: u32,
    method: &Code,
    ops: &mut Vec<Insn>,
    link: &mut Linker<R>,
) -> Option<Plan> {
    let [
        (_, Op::New { name, .. }),
        (
            _,
            Op::Duplicate {
                width: 1,
                beneath: 0,
            },
        ),
        ..,
    ] = ops.as_slice()
    else {
        return None;
    };
    if name != PROPERTIES {
        return None;
    }
    // A defaults argument is an existing reference. Keep the constructor
    // and the whole object so later lookups still see changes to defaults.
    let defaults = matches!(ops.get(2)?.1, Op::Load(Value::Ref(_), _));
    let ctor_index = 2 + usize::from(defaults);
    let Op::Call {
        kind: CallKind::Special,
        method: ctor,
        interface: false,
        ..
    } = &ops.get(ctor_index)?.1
    else {
        return None;
    };
    let desc = if defaults {
        "(Ljava/util/Properties;)V"
    } else {
        "()V"
    };
    if ctor.class != PROPERTIES || ctor.name != CONSTRUCTOR || ctor.descriptor != desc {
        return None;
    }
    let Op::Store(Value::Ref(_), slot) = ops.get(ctor_index + 1)?.1 else {
        return None;
    };
    let mut start = ctor_index + 2;
    // Copying a reference between locals cannot expose the dictionary.
    // Keep the copies in the mutable path and erase them only if the
    // complete continuation reduces to primitive reads.
    let mut aliases = BTreeSet::from([slot]);
    while let [(_, receiver), (_, Op::Store(Value::Ref(_), dest)), ..] = &ops[start..]
        && alias(receiver, &aliases)
    {
        aliases.insert(*dest);
        start += 2;
    }
    let fresh = start;
    // Only literal String arguments on an exact Properties receiver. These
    // puts cannot expose the dictionary to user code before load.
    while let [
        (_, receiver),
        (_, Op::String(_)),
        (_, Op::String(_)),
        (_, set),
        (_, Op::Drop(1)),
        ..,
    ] = &ops[start..]
        && alias(receiver, &aliases)
        && virtual_call(
            set,
            PROPERTIES,
            "setProperty",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;",
        )
    {
        start += 5;
    }
    let (base, end, stream) = if method.handlers.is_empty() {
        if !alias(&ops.get(start)?.1, &aliases) || !is_load(&ops.get(start + 4)?.1) {
            return None;
        }
        (start + 1, start + 5, None)
    } else {
        (
            start,
            start + 24,
            Some({
                let Op::Load(Value::Ref(_), receiver) = ops.get(start + 4)?.1 else {
                    return None;
                };
                if !aliases.contains(&receiver) {
                    return None;
                }
                let input = cleanup(ops.get(start + 3..)?, method, receiver)?;
                if aliases.contains(&input) {
                    return None;
                }
                input
            }),
        )
    };
    let [
        (_, Op::ClassLiteral { name: anchor, .. }),
        (_, Op::String(path)),
        (_, open),
    ] = ops.get(base..base + 3)?
    else {
        return None;
    };
    if anchor != link.classes.name(owner)
        || !virtual_call(
            open,
            "java/lang/Class",
            "getResourceAsStream",
            "(Ljava/lang/String;)Ljava/io/InputStream;",
        )
    {
        return None;
    }
    let (entries, size) = values(owner, path, link)?;
    if !defaults && start == fresh {
        let map: HashMap<_, _> = entries.iter().map(|(k, v)| (k.as_slice(), v)).collect();
        if let Some(file) = link.classes.file(owner)
            && let Some(result) = reduce(ops, aliases, end, stream, &map, &file)
        {
            *ops = result;
            return Some(Plan { helper: None });
        }
    }
    // A single lookup on a fresh dictionary cannot expose an alias to a
    // previous result. Keep the key evaluation, including null handling.
    if let [
        (_, receiver),
        (_, key @ Op::Load(Value::Ref(_), local)),
        (pc, getter),
        ret @ (_, Op::Return(Some(Value::Ref(_)))),
    ] = &ops[end..]
        && start == 4
        && load(receiver, slot)
        && *local != slot
        && Some(*local) != stream
        && virtual_call(
            getter,
            PROPERTIES,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
        )
    {
        let data =
            crate::java::properties::index::encode(entries.into_iter().collect::<HashMap<_, _>>())?;
        let helper = Some((*pc, Action::Lookup(link.property_lookup(data))));
        *ops = vec![(0, key.clone()), (*pc, Op::Nop), ret.clone()];
        return Some(Plan { helper });
    }
    // Retain the real object and every put if the caller observes identity,
    // mutates the dictionary, or passes it on. Never remove a user handler.
    if ops[end..].iter().any(|(_, op)| {
        op.targets().next().is_some() || matches!(op, Op::Load(_,local) if Some(*local)==stream)
    }) {
        return None;
    }
    let data = crate::java::properties::pack_entries(entries, size)?;
    let pc = ops[start + if stream.is_some() { 6 } else { 4 }].0;
    let mut result = ops[..start].to_vec();
    result.push((ops[start].0, Op::Load(Value::Ref(OBJECT), slot)));
    result.push((pc, Op::Nop));
    result.extend_from_slice(&ops[end..]);
    *ops = result;
    Some(Plan {
        helper: Some((pc, Action::Load(link.prepared_load(data)))),
    })
}

fn alias(op: &Op, aliases: &BTreeSet<u16>) -> bool {
    matches!(op, Op::Load(Value::Ref(_), index) if aliases.contains(index))
}

// The receiver has already been consumed. Only a successful primitive
// conversion can replace a lookup; missing keys and errors stay in Java.
fn read_number(ops: &[Insn], map: &HashMap<&[u16], &Vec<u16>>) -> Option<(Number, usize)> {
    let (_, Op::String(key)) = ops.first()? else {
        return None;
    };
    let (default, getter, desc) = match ops.get(1)? {
        (_, Op::String(value)) => (
            Some(value),
            2,
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        ),
        _ => (None, 1, "(Ljava/lang/String;)Ljava/lang/String;"),
    };
    if !virtual_call(&ops.get(getter)?.1, PROPERTIES, "getProperty", desc) {
        return None;
    }
    let value = map.get(key.as_slice()).copied().or(default)?;
    Some((primitive(&ops.get(getter + 1)?.1, value)?, getter + 2))
}

// Follow private static accessors in the class already being executed.
// Require a single read or forwarding call and a matching primitive
// return. Cycles, class initialization edges, monitors, handlers, stores
// and any observable work keep the original invocation.
fn accessor(op: &Op, file: &ClassFile, map: &HashMap<&[u16], &Vec<u16>>) -> Option<Number> {
    use crate::java::classfile::{PRIVATE, STATIC, SYNCHRONIZED};
    let mut seen = BTreeSet::new();
    let mut call = op.clone();
    loop {
        let Op::Call {
            kind: CallKind::Static,
            interface: false,
            method,
            ..
        } = call
        else {
            return None;
        };
        if method.class != file.name {
            return None;
        }
        let result = match method.descriptor.as_str() {
            "(Ljava/util/Properties;)I" | "(Ljava/util/Properties;)Z" => Value::Int,
            "(Ljava/util/Properties;)J" => Value::Long,
            _ => return None,
        };
        let index = file
            .methods
            .iter()
            .position(|m| m.name == method.name && m.descriptor == method.descriptor)?;
        if !seen.insert(index) {
            return None;
        }
        let target = &file.methods[index];
        if target.access & (PRIVATE | STATIC | SYNCHRONIZED) != (PRIVATE | STATIC) {
            return None;
        }
        let code = target.code.as_ref()?;
        if !code.handlers.is_empty() || code.bytes.len() > 24 {
            return None;
        }
        let ops = decode::instructions(file, &code.bytes).ok()?;
        let [
            (_, Op::Load(Value::Ref(_), 0)),
            body @ ..,
            (_, Op::Return(Some(kind))),
        ] = ops.as_slice()
        else {
            return None;
        };
        if *kind != result {
            return None;
        }
        if let [
            (
                _,
                next @ Op::Call {
                    method: forward, ..
                },
            ),
        ] = body
        {
            if forward.descriptor != method.descriptor {
                return None;
            }
            call = next.clone();
            continue;
        }
        let (number, used) = read_number(body, map)?;
        if used != body.len() {
            return None;
        }
        return match (result, number) {
            (Value::Int, Number::Int(n)) if method.descriptor.ends_with('Z') => {
                Some(Number::Int(n & 1))
            }
            (Value::Int, Number::Int(_)) | (Value::Long, Number::Long(_)) => Some(number),
            _ => None,
        };
    }
}

fn reduce(
    ops: &[Insn],
    mut aliases: BTreeSet<u16>,
    end: usize,
    stream: Option<u16>,
    map: &HashMap<&[u16], &Vec<u16>>,
    file: &ClassFile,
) -> Option<Vec<Insn>> {
    // Build the replacement transactionally. Keep PCs on surviving operations
    // for line numbers, and retain a leader at offset zero. All edges must
    // resolve to a single forward path before we can discard the stack maps.
    let mut result = vec![(0, Op::Nop)];
    let mut i = end;
    let mut used = false;
    loop {
        let (pc, op) = ops.get(i)?;
        if alias(op, &aliases) {
            let next = &ops.get(i + 1)?.1;
            if let Op::Store(Value::Ref(_), dest) = next {
                aliases.insert(*dest);
                i += 2;
                continue;
            }
            let number = if matches!(next, Op::Call { .. }) {
                i += 2;
                accessor(next, file, map)?
            } else {
                let (number, consumed) = read_number(&ops[i + 1..], map)?;
                i += consumed + 1;
                number
            };
            used = true;
            if let Number::Int(n) = number
                && let Some(next) = selected_branch(ops, i, n)
            {
                i = next;
                continue;
            }
            result.push((*pc, Op::Constant(number)));
        } else if let Op::Jump(target) = op {
            if target <= pc {
                return None;
            }
            i = ops.binary_search_by_key(target, |(pos, _)| *pos).ok()?;
        } else {
            if matches!(op, Op::Load(_,j) | Op::Store(_,j) | Op::Increment(j,_) if aliases.contains(j) || Some(*j)==stream)
            {
                return None;
            }
            result.push((*pc, op.clone()));
            if matches!(op, Op::Return(_) | Op::Throw) {
                break;
            }
            if op.ends_block() {
                return None;
            }
            i += 1;
        }
    }
    if !used {
        return None;
    }
    Some(result)
}

// Handle both ifeq/ifne on a parsed flag and if_icmp* against a literal.
fn selected_branch(ops: &[Insn], i: usize, n: i32) -> Option<usize> {
    let (right, branch) = match ops.get(i)? {
        (_, Op::Constant(Number::Int(other))) => (*other, i + 1),
        _ => (0, i),
    };
    let (
        pc,
        Op::Branch {
            target,
            comparison: Comparison::Int { instruction, unary },
        },
    ) = ops.get(branch)?
    else {
        return None;
    };
    if *unary != (i == branch) || target <= pc {
        return None;
    }
    let take = match instruction {
        W::I32Eq => n == right,
        W::I32Ne => n != right,
        W::I32LtS => n < right,
        W::I32LeS => n <= right,
        W::I32GtS => n > right,
        W::I32GeS => n >= right,
        _ => return None,
    };
    if take {
        ops.binary_search_by_key(target, |(pos, _)| *pos).ok()
    } else {
        Some(branch + 1)
    }
}

// Link one helper and one lazy byte array per distinct table.
pub(in crate::wasm::bytecode) fn lookup<R: Read + Seek>(
    data: Vec<u8>,
    link: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    use super::super::documents::{cast, nonnull};
    let string = link.runtime_string();
    let bytes = link.classes.load("[B")?;
    let global = link.global(Value::Ref(bytes));
    let len = i32::try_from(data.len())?;
    let segment = link.passive_data(data);
    let mut code = Vec::new();
    nonnull(0, link, &mut code);
    code.extend([
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::I32Const(len),
        W::ArrayNewData {
            array_type_index: bytes,
            array_data_index: segment,
        },
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
        cast(bytes),
        W::LocalGet(0),
        cast(string),
        W::Call(link.import(Import::PropertyLookup)),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(string)],
            result: Some(Value::Ref(string)),
        },
        Body::new([], code),
    ))
}
