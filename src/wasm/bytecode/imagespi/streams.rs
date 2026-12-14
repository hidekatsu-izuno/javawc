use super::*;
pub(in crate::wasm::bytecode) fn create_stream<R: Read + Seek>(
    class: u32,
    input: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    required(0, l, c);
    let (category, direction) = if input {
        (ImageInputStreamSpi, "Input")
    } else {
        (ImageOutputStreamSpi, "Output")
    };
    let (disabled, directory) = l.image_io_cache();
    let spi = l.classes.load_builtin(io(category));
    let desc =
        format!("(Ljava/lang/Object;ZLjava/io/File;)Ljavax/imageio/stream/Image{direction}Stream;");
    c.extend([
        W::Call(static_call(
            class,
            io(IIORegistry),
            "getDefaultInstance",
            "()Ljavax/imageio/spi/IIORegistry;",
            l,
        )?),
        W::Call(l.class_mirror(spi).1),
        W::I32Const(1),
        call(
            io(ServiceRegistry),
            "getServiceProviders",
            "(Ljava/lang/Class;Z)Ljava/util/Iterator;",
            l,
        )?,
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        call(ITER, "hasNext", "()Z", l)?,
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        call(ITER, "next", "()Ljava/lang/Object;", l)?,
        W::LocalTee(2),
        call(
            io(category),
            &format!("get{direction}Class"),
            "()Ljava/lang/Class;",
            l,
        )?,
        W::LocalGet(0),
        call(Builtin::Class, "isInstance", HAS, l)?,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(2),
        W::LocalGet(0),
        W::GlobalGet(disabled),
        W::I32Eqz,
        W::GlobalGet(directory),
        call(
            io(category),
            &format!("create{direction}StreamInstance"),
            &desc,
            l,
        )?,
        W::Return,
        W::End,
        W::End,
        NIL,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
pub(super) fn source(k: Class) -> Option<(&'static str, bool)> {
    Some(match k {
        StreamInputProvider => ("java/io/InputStream", true),
        StreamOutputProvider => ("java/io/OutputStream", false),
        FileInputProvider => ("java/io/File", true),
        FileOutputProvider => ("java/io/File", false),
        RandomAccessFileInputProvider => ("java/io/RandomAccessFile", true),
        RandomAccessFileOutputProvider => ("java/io/RandomAccessFile", false),
        _ => return None,
    })
}
pub(super) fn install<R: Read + Seek>(
    category: Class,
    list: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    for &k in Class::ALL {
        let Some((arg, _)) = source(k) else { continue };
        if k.parent() != io(category) {
            continue;
        }
        let t = l.classes.load(arg)?;
        c.extend([
            W::LocalGet(list),
            W::Call(concat::word("JavaWC", l)),
            W::Call(concat::word("1.0", l)),
            W::Call(l.class_mirror(t).1),
            W::StructNew(l.builtin_instance(io(k))),
            call(LIST, "add", HAS, l)?,
            W::Drop,
        ]);
    }
    Ok(())
}
pub(super) fn provider<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(k, n, _, _) = m;
    let (arg, input) = source(k).unwrap();
    let stream = arg.ends_with("Stream");
    if n == "getDescription" {
        c.push(W::Call(concat::word(arg, l)));
        return Ok(vec![]);
    }
    if n == "canUseCacheFile" {
        c.push(W::I32Const(stream as i32));
        return Ok(vec![]);
    }
    let ty = l.classes.load(arg)?;
    c.push(W::LocalGet(1));
    l.type_test(ty, c);
    c.push(W::I32Eqz);
    reject(BAD, l, c);
    let side = if input { "Input" } else { "Output" };
    for &prefix in if stream {
        &["MemoryCache", "FileCache"][..]
    } else {
        &["File"][..]
    } {
        if prefix == "MemoryCache" {
            c.extend([W::LocalGet(2), W::I32Eqz, W::If(BlockType::Empty)]);
        }
        let target = api(&format!("javax/imageio/stream/{prefix}Image{side}Stream"));
        let desc = if prefix == "FileCache" {
            format!("(L{arg};Ljava/io/File;)V")
        } else {
            format!("(L{arg};)V")
        };
        let (t, ctor) = collections::constructor(class, target, &desc, l)?;
        c.extend([W::StructNewDefault(t), W::LocalTee(4), W::LocalGet(1)]);
        if prefix == "FileCache" {
            c.push(W::LocalGet(3))
        }
        c.extend([W::Call(ctor), W::LocalGet(4)]);
        if prefix == "MemoryCache" {
            c.extend([W::Return, W::End]);
        }
    }
    Ok(vec![PAYLOAD])
}
