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
    class_archive([(name, class)])
}

pub(super) fn class_archive<'a>(
    classes: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Cursor<Vec<u8>> {
    let mut jar = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, class) in classes {
        jar.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        jar.write_all(class).unwrap();
    }
    jar.finish().unwrap()
}
