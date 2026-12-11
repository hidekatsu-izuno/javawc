//! Shared witnesses for the CookieHandler calls used by live URL connections.

use super::*;

pub(super) fn callback_inputs<R: Read + Seek>(
    class: u32,
    include_bytes: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let list = linker.builtin_instance(Builtin::Collections(collections::Class::ImmutableList));
    let string = linker.runtime_string();
    linker.http_upload(http::upload::Support::UrlCookies);
    linker.http_upload(http::upload::Support::UrlCookieIoError);

    field(class, COOKIE_HANDLER, 0, code);
    code.push(W::ArrayNewFixed {
        array_type_index: chars,
        array_size: 0,
    });
    if include_bytes {
        let bytes = linker.classes.load("[B")?;
        code.push(W::ArrayNewFixed {
            array_type_index: bytes,
            array_size: 0,
        });
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 0,
        },
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::StructNew(string),
    ]);
    collections::snapshot_list(linker, code, |_, code| {
        code.push(W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 0,
        });
        Ok(())
    })?;
    code.push(cast(list));
    Ok(())
}
