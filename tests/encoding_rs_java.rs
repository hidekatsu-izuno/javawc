//! Test the same public API as transitive Cargo dependencies, without a JVM.
use encoding_rs::{CoderResult, Encoding, java};

#[test]
fn labels() {
    for release in [8, 11, 17, 21, 25] {
        for entry in &java::charsets::registry(release).entries {
            let codec = java::for_label(entry.name.as_bytes(), release).unwrap();
            assert_eq!(codec.name(), entry.name);
            for alias in &entry.aliases {
                assert_eq!(
                    java::for_label(alias.as_bytes(), release),
                    Some(codec),
                    "{alias}"
                );
            }
            if release == 25 {
                assert_eq!(Encoding::for_label(entry.name.as_bytes()), Some(codec));
            }
        }
    }
}

#[test]
fn java_round_trip() {
    for (label, bytes, expected) in [
        ("CESU-8", &[0xed, 0xa0, 0xbd, 0xed, 0xb8, 0x80][..], "😀"),
        ("x-EUC-TW", &[0x8e, 0xa4, 0xa1, 0xa1], "\u{20086}"),
        ("x-IBM964", &[0x8e, 0xac, 0xa1, 0xa1], "\u{e000}"),
        ("Shift_JIS", &[0x81, 0x60][..], "〜"),
        ("windows-31j", &[0x81, 0x60], "～"),
        ("ISO-8859-1", &[0x80], "\u{80}"),
        ("x-IBM300", &[0x40, 0x40], "\u{3000}"),
        ("x-IBM930", &[14, 64, 64, 15], "\u{3000}"),
        ("IBM037", &[0xc1, 0xf1], "A1"),
        ("EUC-JP", &[0xa1, 0xc1], "〜"),
        ("x-UTF-16LE-BOM", &[255, 254, 65, 0], "A"),
        ("X-UTF-32LE-BOM", &[255, 254, 0, 0, 65, 0, 0, 0], "A"),
        ("X-UTF-32BE-BOM", &[0, 0, 254, 255, 0, 0, 0, 65], "A"),
        ("UTF-16", &[0xfe, 0xff, 0, 65], "A"),
        ("UTF-32LE", &[0x00, 0xf6, 1, 0], "😀"),
        ("Big5-HKSCS", &[0x87, 0x45], "\u{27267}"),
        ("x-Big5-HKSCS-2001", &[0x88, 0x45], "\u{2010c}"),
        ("x-MS950-HKSCS", &[0xc8, 0x7a], "\u{200cc}"),
        ("x-IBM33722", &[0x5c, 0x7e], "¥‾"),
        ("x-SJIS_0213", &[0x82, 0xf5], "か゚"),
        ("x-MS932_0213", &[0x82, 0xf5], "か゚"),
        ("x-SJIS_0213", &[0xf0, 0x40], "𠂉"),
        ("x-ISCII91", &[0xa1, 0xe9], "ॐ"),
        ("x-ISCII91", &[0xe8, 0xe8], "\u{094d}\u{200c}"),
        ("x-ISO-2022-CN-GB", b"\x1b$)A\x0eVP", "中"),
        ("x-ISO-2022-CN-CNS", b"\x1b$*H\x1bN!!", "\u{4e42}"),
        ("ISO-2022-KR", b"\x1b$)C\x0e0!", "가"),
        ("ISO-2022-JP", b"\x1b$BF|K\\\x1b(B", "日本"),
        ("ISO-2022-JP-2", b"\x1b$(D\x22\x71\x1b(B", "№"),
        ("x-windows-50221", b"\x1b(I!\x1b(B", "｡"),
        ("GB18030", &[0x94, 0x39, 0xfc, 0x36], "😀"),
    ] {
        let codec = Encoding::for_label(label.as_bytes()).unwrap();
        assert_eq!(
            codec
                .decode_without_bom_handling_and_without_replacement(bytes)
                .unwrap(),
            expected
        );
        assert_eq!(codec.encode(expected).0.as_ref(), bytes, "{label}");
        for cut in 0..=bytes.len() {
            let mut d = codec.new_decoder_without_bom_handling();
            let mut out = [0; 16];
            let (r, n, w, err) = d.decode_to_utf16(&bytes[..cut], &mut out, false);
            assert_eq!((r, n, err), (CoderResult::InputEmpty, cut, false));
            let (r, n, z, err) = d.decode_to_utf16(&bytes[cut..], &mut out[w..], true);
            assert_eq!(
                (r, n, err),
                (CoderResult::InputEmpty, bytes.len() - cut, false)
            );
            assert_eq!(
                String::from_utf16(&out[..w + z]).unwrap(),
                expected,
                "{label} split {cut}"
            );
        }
    }
    assert_eq!(encoding_rs::SHIFT_JIS.decode(&[0x81, 0x60]).0, "〜");
}

#[test]
fn malformed_retry() {
    let mut d = Encoding::for_label(b"US-ASCII")
        .unwrap()
        .new_decoder_without_bom_handling();
    assert_eq!(
        d.decode_to_utf8(&[0xff], &mut [0; 2], true),
        (CoderResult::OutputFull, 0, 0, false)
    );
    let mut out = [0; 3];
    assert_eq!(
        d.decode_to_utf8(&[0xff], &mut out, true),
        (CoderResult::InputEmpty, 1, 3, true)
    );
    assert_eq!(&out, "�".as_bytes());
}

#[test]
fn xml_declaration_uses_java_tables() {
    for (label, expected) in [("Shift_JIS", "〜"), ("windows-31j", "～")] {
        let mut xml = format!("<?xml version='1.0' encoding='{label}'?><v>").into_bytes();
        xml.extend_from_slice(b"\x81\x60</v>");
        let doc = fastxml::Parser::from(xml.as_slice()).parse().unwrap();
        let root = doc.get_root_element_ro().unwrap();
        assert_eq!(root.get_content().unwrap(), expected);
    }
}

#[test]
fn replacement_bytes() {
    let ascii = Encoding::for_label(b"ascii").unwrap();
    let (bytes, _, errors) = ascii.encode("a雪b");
    assert!(errors);
    assert_eq!(bytes.as_ref(), b"a?b");
    let mut encoder = ascii.new_encoder();
    let mut out = [0; 1];
    assert_eq!(
        encoder.encode_from_utf8("雪", &mut out, true),
        (CoderResult::InputEmpty, 3, 1, true)
    );
    assert_eq!(&out, b"?");
    let jis = Encoding::for_label(b"x-JIS0208").unwrap();
    assert_eq!(jis.encode("😀").0.as_ref(), &[0x21, 0x29]);
}

#[test]
fn ebcdic_shift_retry() {
    let mut e = Encoding::for_label(b"cp930").unwrap().new_encoder();
    let mut out = [0; 4];
    assert_eq!(
        e.encode_from_utf8("\u{3000}", &mut out[..1], false),
        (CoderResult::OutputFull, 0, 1, false)
    );
    assert!(e.has_pending_state());
    assert_eq!(
        e.encode_from_utf8("\u{3000}", &mut out[1..3], true),
        (CoderResult::OutputFull, 3, 2, false)
    );
    assert_eq!(
        e.encode_from_utf8("", &mut out[3..], true),
        (CoderResult::InputEmpty, 0, 1, false)
    );
    assert!(!e.has_pending_state());
    assert_eq!(out, [14, 64, 64, 15]);
}

#[test]
fn jis0213_composite_retry() {
    for name in [b"x-SJIS_0213".as_slice(), b"x-MS932_0213"] {
        let charset = Encoding::for_label(name).unwrap();
        let mut e = charset.new_encoder();
        let mut out = [0; 2];
        assert_eq!(
            e.encode_from_utf8("か", &mut [], false),
            (CoderResult::InputEmpty, 3, 0, false)
        );
        assert!(e.has_pending_state());
        assert_eq!(
            e.encode_from_utf8("\u{309a}", &mut out[..1], true),
            (CoderResult::OutputFull, 0, 0, false)
        );
        assert_eq!(
            e.encode_from_utf8("\u{309a}", &mut out, true),
            (CoderResult::InputEmpty, 3, 2, false)
        );
        assert_eq!(out, [0x82, 0xf5]);
        assert!(!e.has_pending_state());
        let mut d = charset.new_decoder_without_bom_handling();
        let mut units = [0; 2];
        assert_eq!(
            d.decode_to_utf16(&out, &mut units[..1], true),
            (CoderResult::OutputFull, 0, 0, false)
        );
        assert_eq!(
            d.decode_to_utf16(&out, &mut units, true),
            (CoderResult::InputEmpty, 2, 2, false)
        );
        assert_eq!(units, [0x304b, 0x309a]);
    }
}

#[test]
fn iscii_context_retry() {
    let codec = Encoding::for_label(b"ISCII91").unwrap();
    let mut decoder = codec.new_decoder_without_bom_handling();
    let mut out = [0; 3];
    assert_eq!(
        decoder.decode_to_utf8(&[0xa1], &mut [], false),
        (CoderResult::InputEmpty, 1, 0, false)
    );
    assert_eq!(
        decoder.decode_to_utf8(&[0xe9], &mut out[..2], true),
        (CoderResult::OutputFull, 0, 0, false)
    );
    assert_eq!(
        decoder.decode_to_utf8(&[0xe9], &mut out, true),
        (CoderResult::InputEmpty, 1, 3, false)
    );
    assert_eq!(&out, "ॐ".as_bytes());
    let mut decoder = codec.new_decoder_without_bom_handling();
    let mut units = [0; 2];
    assert_eq!(
        decoder.decode_to_utf16(&[0xa1, b'A'], &mut units[..1], true),
        (CoderResult::OutputFull, 2, 1, false)
    );
    assert_eq!(
        decoder.decode_to_utf16(&[], &mut units[1..], true),
        (CoderResult::InputEmpty, 0, 1, false)
    );
    assert_eq!(units, [0x0901, 65]);
}

#[test]
fn iso2022jp_transitions() {
    let jp = Encoding::for_label(b"ISO-2022-JP").unwrap();
    let mut e = jp.new_encoder();
    let mut bytes = [0; 8];
    assert_eq!(
        e.encode_from_utf8("日", &mut bytes[..3], false),
        (CoderResult::OutputFull, 0, 3, false)
    );
    assert!(e.has_pending_state());
    assert_eq!(
        e.encode_from_utf8("日", &mut bytes[3..5], true),
        (CoderResult::OutputFull, 3, 2, false)
    );
    assert_eq!(
        e.encode_from_utf8("", &mut bytes[5..], true),
        (CoderResult::InputEmpty, 0, 3, false)
    );
    assert_eq!(&bytes, b"\x1b$BF|\x1b(B");
    assert_eq!(jp.encode("😀").0.as_ref(), b"\x1b$B!)\x1b(B");
    assert_eq!(
        encoding_rs::ISO_2022_JP.encode("😀").0.as_ref(),
        b"\x1b$B!)\x1b(B"
    );
    assert_eq!(jp.decode_without_bom_handling(b"\x0e1\x0fA").0, "ｱA");
    let label = b"windows-iso2022jp";
    assert!(java::for_label(label, 8).unwrap().encode("«").2);
    assert_eq!(
        java::for_label(label, 11).unwrap().encode("«").0.as_ref(),
        b"\x1b$B\"c\x1b(B"
    );
}

#[test]
fn iso2022kr_transitions() {
    let kr = Encoding::for_label(b"csISO2022KR").unwrap();
    let mut e = kr.new_encoder();
    let mut bytes = [0; 16];
    assert_eq!(
        e.encode_from_utf8("가", &mut bytes[..6], false),
        (CoderResult::OutputFull, 0, 0, false)
    );
    assert_eq!(
        e.encode_from_utf8("가", &mut bytes[..7], false),
        (CoderResult::InputEmpty, 3, 7, false)
    );
    assert_eq!(
        e.encode_from_utf8("\n가", &mut bytes[7..], true),
        (CoderResult::InputEmpty, 4, 9, false)
    );
    assert_eq!(&bytes, b"\x1b$)C\x0e0!\x0f\n\x1b$)C\x0e0!");
    assert_eq!(kr.decode_without_bom_handling(&bytes).0, "가\n가");
}

#[test]
fn iso2022cn_transitions() {
    let cn = Encoding::for_label(b"csISO2022CN").unwrap();
    let data = b"\x1b$)G\x0eDc\x1bN!!VP\x0f\x1bO!!";
    for split in 0..=data.len() {
        let mut decoder = cn.new_decoder_without_bom_handling();
        let mut output = [0; 8];
        let (r, n, w, bad) = decoder.decode_to_utf16(&data[..split], &mut output, false);
        assert_eq!((r, n, bad), (CoderResult::InputEmpty, split, false));
        let (r, n, z, bad) = decoder.decode_to_utf16(&data[split..], &mut output[w..], true);
        assert_eq!(
            (r, n, bad),
            (CoderResult::InputEmpty, data.len() - split, false)
        );
        assert_eq!(String::from_utf16(&output[..w + z]).unwrap(), "中乂中丨");
    }
    let mut encoder = Encoding::for_label(b"ISO2022CN_CNS").unwrap().new_encoder();
    let mut out = [0; 8];
    assert_eq!(
        encoder.encode_from_utf8("乂", &mut out[..7], false),
        (CoderResult::OutputFull, 0, 0, false)
    );
    assert_eq!(
        encoder.encode_from_utf8("乂", &mut out, true),
        (CoderResult::InputEmpty, 3, 8, false)
    );
    assert_eq!(&out, b"\x1b$*H\x1bN!!");
}

#[test]
fn jis_auto_detect() {
    let auto = Encoding::for_label(b"JISAutoDetect").unwrap();
    for (input, expected) in [
        (&b"abc"[..], "abc"),
        (b"\x1b$B$\x22\x1b(B", "あ"),
        (b"\x82\xa0", "あ"),
        (b"\xa4\xa2\xa4\xa4", "あい"),
        // The distinguishing kana lie beyond the raw decoder's byte buffer.
        (b"\xa4\xa2abcde\xa4\xa4", "あabcdeい"),
    ] {
        assert_eq!(
            auto.decode_without_bom_handling_and_without_replacement(input)
                .unwrap(),
            expected
        );
    }
    let mut decoder = auto.new_decoder_without_bom_handling();
    let mut out = [0; 8];
    assert_eq!(
        decoder.decode_to_utf16(&[0x82], &mut out, false),
        (CoderResult::InputEmpty, 1, 0, false)
    );
    assert_eq!(
        decoder.decode_to_utf16(&[0xa0], &mut out, true),
        (CoderResult::InputEmpty, 1, 1, false)
    );
    assert_eq!(out[0], 0x3042);
}
