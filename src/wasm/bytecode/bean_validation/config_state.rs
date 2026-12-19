//! Programmatic bootstrap settings visible to ValidationProvider callbacks.
//! Service defaults and XML are applied separately when building the factory.
use super::*;
use custom::metadata::collection;

const PROPERTIES: u32 = 7;
const MAPPINGS: u32 = 8;
const TRAVERSABLE: u32 = 9;
const ADD: &str = "(Ljava/lang/Object;)Z";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    code: u8,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match code {
        0 => {
            let info = l.builtin_instance(B(BootstrapInfoImpl));
            field(class, 0, 0, c);
            c.extend([
                cast(info),
                W::StructGet {
                    struct_type_index: info,
                    field_index: 0,
                },
            ]);
        }
        1 => field(class, 6, 0, c),
        2 | 8 => {
            let slot = if code == 2 { MAPPINGS } else { PROPERTIES };
            ensure_collection(class, slot, 1, l, c)?;
            c.push(W::LocalGet(1));
            if slot == MAPPINGS {
                freeze_set(class, l, c)?;
            } else {
                c.push(W::Call(static_call(
                    class,
                    J(C::Collections),
                    "unmodifiableMap",
                    "(Ljava/util/Map;)Ljava/util/Map;",
                    l,
                )?));
            }
            return Ok(vec![PAYLOAD]);
        }
        3 => return extractors(class, l, c),
        4 => field(class, 4, 0, c),
        5 => field(class, TRAVERSABLE, 0, c),
        6 => field(class, 3, 0, c),
        7 => field(class, 2, 0, c),
        9 => {
            // The last value supplied for a key wins.
            nonnull_with(1, ILLEGAL, l, c);
            nonnull_with(2, ILLEGAL, l, c);
            ensure_collection(class, PROPERTIES, 3, l, c)?;
            c.extend([
                W::LocalGet(3),
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(J(C::Map), "put", PUT, l)?),
                W::Drop,
                W::LocalGet(0),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        10 => {
            nonnull_with(1, ILLEGAL, l, c);
            ensure_collection(class, MAPPINGS, 2, l, c)?;
            // The SPI guarantees mark/reset. A markable stream retains
            // its identity and the caller continues to own its lifetime.
            let (buffer, init) = collections::constructor(
                class,
                Builtin::BufferedInputStream,
                "(Ljava/io/InputStream;)V",
                l,
            )?;
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::InputStream,
                    "markSupported",
                    "()Z",
                    l,
                )?),
                W::I32Eqz,
                W::If(EMPTY),
                W::StructNewDefault(buffer),
                W::LocalTee(3),
                W::LocalGet(1),
                W::Call(init),
                W::LocalGet(3),
                W::LocalSet(1),
                W::End,
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(virtual_call(J(C::Set), "add", ADD, l)?),
                W::Drop,
                W::LocalGet(0),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }
        11 => c.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            W::StructSet {
                struct_type_index: class,
                field_index: TRAVERSABLE,
            },
            W::LocalGet(0),
        ]),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn ensure_collection<R: Read + Seek>(
    class: u32,
    slot: u32,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let ty = if slot == PROPERTIES {
        C::LinkedHashMap
    } else {
        C::LinkedHashSet
    };
    field(class, slot, 0, c);
    c.extend([W::LocalTee(local), W::RefIsNull, W::If(EMPTY)]);
    collection(J(ty), local, l, c)?;
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
        W::End,
    ]);
    Ok(())
}

fn freeze_set<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(W::Call(static_call(
        class,
        J(C::Collections),
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        l,
    )?));
    Ok(())
}

// extractor::context::add stores instances by extracted container and type
// parameter in the configuration's registration array. Unused slots are null.
fn extractors<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    collection(J(C::LinkedHashSet), 1, l, c)?;
    field(class, 1, 0, c);
    c.extend([
        W::LocalSet(2),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(4),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(array),
        W::LocalGet(4),
        W::ArrayGet(array),
        W::LocalTee(3),
        W::RefIsNull,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(1),
        W::LocalGet(3),
        W::Call(virtual_call(J(C::Set), "add", ADD, l)?),
        W::Drop,
        W::End,
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
    ]);
    freeze_set(class, l, c)?;
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
