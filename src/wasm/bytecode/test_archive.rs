//! Handcrafted class files and archives shared by compiler and runtime tests.
use std::io::{Cursor, Write};

pub(super) fn class_with_constants(constants: &[&[u8]]) -> Vec<u8> {
    let mut bytes = vec![0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 52];
    words(&mut bytes, &[1 + constants.len() as u16]);
    for constant in constants {
        bytes.extend_from_slice(constant);
    }
    bytes
}

pub(super) fn words(bytes: &mut Vec<u8>, words: &[u16]) {
    bytes.extend(words.iter().flat_map(|word| word.to_be_bytes()));
}

pub(super) fn jar(name: &str, class: &[u8]) -> Cursor<Vec<u8>> {
    let main = name.split('.').next().unwrap().replace('/', ".");
    executable_jar(&main, [(name, class)])
}

pub(super) fn executable_jar<'a>(
    main: &str,
    entries: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Cursor<Vec<u8>> {
    let manifest = format!("Manifest-Version: 1.0\r\nMain-Class: {main}\r\n\r\n");
    let mut files: Vec<_> = entries.into_iter().collect();
    files.push(("META-INF/MANIFEST.MF", manifest.as_bytes()));
    class_archive(files)
}

pub(super) fn class_archive<'a>(
    classes: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Cursor<Vec<u8>> {
    let mut jar = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, class) in classes {
        if name.ends_with('/') {
            jar.add_directory(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            continue;
        }
        // Boot launchers open nested libraries directly in the outer ZIP.
        let mut options = zip::write::SimpleFileOptions::default();
        if name.starts_with("BOOT-INF/lib/") && name.ends_with(".jar") {
            options = options.compression_method(zip::CompressionMethod::Stored);
        }
        jar.start_file(name, options).unwrap();
        jar.write_all(class).unwrap();
    }
    jar.finish().unwrap()
}
