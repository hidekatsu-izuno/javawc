//! The explicit NullCipher class is a copying stream adapter. It is never
//! selected by Cipher.getInstance or used as a fallback for EVP failures.
use super::*;
use W::{I32Const as Int, LocalGet as Get, LocalSet as Set};

pub(super) fn begin<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let ty = l.classes.load_builtin(Builtin::Crypto(NullCipher));
    c.extend([
        Get(0),
        W::RefTestNonNull(HeapType::Concrete(ty)),
        W::If(BlockType::Empty),
    ]);
}

pub(super) fn arrays<R: Read + Seek>(
    action: i32,
    shape: Arrays,
    bytes: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    begin(l, c);
    let len = shape.locals_start();
    let result = len + 4;
    if action == jce::AAD {
        throw(Builtin::UnsupportedOperationException, l, c);
    } else if matches!(shape, Arrays::OnlyOutput | Arrays::NoInput) {
        c.push(if shape == Arrays::OnlyOutput {
            Int(0)
        } else {
            NULL
        });
    } else {
        if let Some((out, offset)) = shape.output() {
            c.extend([Get(len), Get(len + 1), W::I32GtU]);
            fail_if(Builtin::ArrayIndexOutOfBoundsException, l, c);
            c.extend([Get(out), cast(bytes), offset.map_or(Int(0), Get)]);
        } else {
            c.extend([
                Get(len),
                W::ArrayNewDefault(bytes),
                W::LocalTee(result),
                cast(bytes),
                Int(0),
            ]);
        }
        c.extend([
            Get(1),
            cast(bytes),
            if shape == Arrays::Whole {
                Int(0)
            } else {
                Get(2)
            },
            Get(len),
            copy(bytes),
            Get(if shape.output().is_some() {
                len
            } else {
                result
            }),
        ]);
    }
    c.extend([W::Return, W::End]);
}

pub(super) fn buffers<R: Read + Seek>(
    action: i32,
    layout: Layout,
    count: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    begin(l, c);
    if action == jce::AAD {
        throw(Builtin::UnsupportedOperationException, l, c);
    } else {
        layout.remaining(1, c);
        c.push(Set(count));
        layout.remaining(2, c);
        c.extend([Get(count), W::I32LtU]);
        fail_if(Builtin::Crypto(ShortBuffer), l, c);
        layout.positioned_contents(2, c);
        layout.positioned_contents(1, c);
        c.extend([Get(count), copy(layout.array)]);
        layout.set(1, POSITION, c, |c| layout.get(1, LIMIT, c));
        layout.set(2, POSITION, c, |c| {
            layout.get(2, POSITION, c);
            c.extend([Get(count), W::I32Add]);
        });
        c.push(Get(count));
    }
    c.extend([W::Return, W::End]);
}
