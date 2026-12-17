//! The provider identity shared by the built-in TLS and key-generation factories.

use super::*;

const LEGACY_INFO: &str = "Sun JSSE provider(PKCS12, SunX509/PKIX key/trust factories, SSLv3/TLSv1/TLSv1.1/TLSv1.2/TLSv1.3)";
const INFO: &str = "Sun JSSE provider(PKCS12, SunX509/PKIX key/trust factories, SSLv3/TLSv1/TLSv1.1/TLSv1.2/TLSv1.3/DTLSv1.0/DTLSv1.2)";

pub(super) fn instance<R: Read + Seek>(
    jce: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const INSTANCE: u32 = 1;
    let release = linker.classes.target_release();
    let owner = if jce {
        Class::SunJce
    } else if release <= 11 {
        Class::LegacySunJsse
    } else {
        Class::SunJsse
    };
    let provider = linker.builtin_instance(owner.builtin());
    let cache = linker
        .object_constant(
            LOOKUP,
            if jce {
                "sunJceProvider"
            } else {
                "sunJsseProvider"
            },
        )
        .index;
    let base = linker.classes.load_builtin(PROVIDER);
    let descriptor = if release == 8 {
        "(Ljava/lang/String;DLjava/lang/String;)V"
    } else {
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V"
    };
    let init = linker
        .construct(
            provider,
            &MethodRef {
                class: PROVIDER.name().into(),
                name: "<init>".into(),
                descriptor: descriptor.into(),
            },
            base,
            provider,
        )?
        .context("SunJSSE provider initializer")?;
    code.extend([
        W::GlobalGet(cache),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(provider),
        W::LocalTee(INSTANCE),
        W::Call(word(if jce { "SunJCE" } else { "SunJSSE" }, linker)),
    ]);
    code.push(if release == 8 {
        W::F64Const(1.8.into())
    } else {
        W::Call(word(&release.to_string(), linker))
    });
    code.extend([
        W::Call(word(
            if jce {
                "SunJCE Provider (OpenSSL key generation)"
            } else if release == 8 {
                LEGACY_INFO
            } else {
                INFO
            },
            linker,
        )),
        W::Call(init),
        W::LocalGet(INSTANCE),
        W::GlobalSet(cache),
        W::End,
        W::GlobalGet(cache),
    ]);
    Ok(())
}
