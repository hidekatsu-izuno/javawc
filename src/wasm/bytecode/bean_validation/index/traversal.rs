//! A denied property must not evaluate its getter. Only query the resolver
//! after group selection, and carry the parent path through nested @Valid.
use super::*;
use crate::wasm::bytecode::exceptions;

const CALLBACK: &str = "(Ljava/lang/Object;Ljakarta/validation/Path$Node;Ljava/lang/Class;Ljakarta/validation/Path;Ljava/lang/annotation/ElementType;)Z";

pub(super) fn guard<R: Read + Seek>(
    member: &Member,
    cascading: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let engine = l.builtin_instance(B(Engine));
    field(engine, 8, 0, c);
    c.extend([W::LocalTee(TEMP), W::RefIsNull, W::I32Eqz, W::If(EMPTY)]);
    // READ is zero before the first active constraint, -1 when denied
    // and 1 after read() has cached the value.
    c.extend([W::LocalGet(READ), W::I32Eqz, W::If(EMPTY)]);
    check(member, false, l, c)?;
    c.extend([
        W::I32Eqz,
        W::If(EMPTY),
        W::I32Const(-1),
        W::LocalSet(READ),
        W::End,
        W::End,
        W::LocalGet(READ),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
    ]);
    if cascading {
        check(member, true, l, c)?;
        c.extend([W::I32Eqz, W::BrIf(1)]);
    }
    c.push(W::End);
    Ok(())
}

fn check<R: Read + Seek>(
    member: &Member,
    cascading: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let kind = if matches!(member.source, Source::Getter(..)) {
        "METHOD"
    } else {
        "FIELD"
    };
    let element = l.object_constant(Builtin::Annotation(annotation::Class::ElementType), kind);
    let name = concat::word(&member.name, l);
    let (method, error) = if cascading {
        (
            "isCascadable",
            "HV000042: Call to TraversableResolver.isCascadable() threw an exception.",
        )
    } else {
        (
            "isReachable",
            "HV000041: Call to TraversableResolver.isReachable() threw an exception.",
        )
    };
    c.push(W::Block(BlockType::Result(ValType::I32)));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(TEMP),
        W::LocalGet(1),
        W::Call(name),
        W::Call(name),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(B(Segment))),
        W::LocalGet(ROOT_TYPE),
    ]);
    cascade::parent_path(l, c);
    c.extend([
        W::Call(l.initialize(element.owner)),
        W::GlobalGet(element.index),
        W::Call(virtual_call(B(Traversable), method, CALLBACK, l)?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(TEMP));
    let runtime = l.classes.load_builtin(Builtin::RuntimeException);
    l.type_test(runtime, c);
    c.extend([
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(ERROR),
        W::LocalGet(TEMP),
        W::Call(concat::word(error, l)),
        true,
    ));
    c.extend([W::Throw(exceptions::TAG), W::End]);
    Ok(())
}
