//! Response locale and the charset mappings of the deployed application.

use std::collections::HashMap;

use hyper::header::{self, HeaderValue};
use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, EqRef, Linker, OwnedRooted, Result, Rooted};

use super::{Exchange, GuestArray, Host, active, parameters::guest_units};

#[derive(Default)]
pub(super) struct State {
    // The unset state uses the deployment's default locale. A null argument
    // to setLocale is observable until a full response reset.
    locale: Option<Option<OwnedRooted<EqRef>>>,
    language: Option<HeaderValue>,
}

impl State {
    pub(super) fn apply_header(&self, headers: &mut super::response_headers::Fields) {
        if let Some(language) = &self.language {
            headers.insert(header::CONTENT_LANGUAGE, language.clone());
        }
    }
}

pub(super) struct Charsets(HashMap<String, Vec<u16>>);

impl Charsets {
    pub(super) fn new(mappings: Vec<(String, String)>) -> Self {
        Self(
            mappings
                .into_iter()
                .map(|(locale, charset)| (locale, charset.encode_utf16().collect()))
                .collect(),
        )
    }

    fn find(&self, locale: &str, language: &str, region: &str) -> Option<Vec<u16>> {
        let locale = locale.to_ascii_lowercase().replace('_', "-");
        let language = language.to_ascii_lowercase();
        let regional = format!("{language}-{}", region.to_ascii_lowercase());
        self.0
            .get(&locale)
            .or_else(|| self.0.get(&regional))
            .or_else(|| self.0.get(&language))
            .cloned()
            .or_else(|| {
                matches!(language.as_str(), "en" | "fr")
                    .then(|| "ISO-8859-1".encode_utf16().collect())
            })
    }
}

pub(super) fn link(linker: &mut Linker<Host>) -> Result<()> {
    linker.func_wrap(MODULE, Import::ServletGetResponseLocale.name(), get_locale)?;
    linker.func_wrap(MODULE, Import::ServletSetResponseLocale.name(), set_locale)?;
    Ok(())
}

fn get_locale(mut caller: Caller<'_, Host>, token: i64) -> Result<(i32, Option<Rooted<EqRef>>)> {
    let state = active(&mut caller, token).and_then(|response| response.locale.locale.clone());
    Ok(match state {
        Some(value) => (1, value.map(|locale| locale.to_rooted(&mut caller))),
        None => (0, None),
    })
}

fn set_locale(
    mut caller: Caller<'_, Host>,
    token: i64,
    locale: Option<Rooted<EqRef>>,
    tag: Option<GuestArray>,
    name: Option<GuestArray>,
    language: Option<GuestArray>,
    region: Option<GuestArray>,
) -> Result<()> {
    if !active(&mut caller, token).is_some_and(Exchange::accepts_response_locale) {
        return Ok(());
    }
    let (language_header, encoding) = if locale.is_some() {
        let tag = guest_string(&mut caller, tag)?;
        let name = guest_string(&mut caller, name)?;
        let language = guest_string(&mut caller, language)?;
        let region = guest_string(&mut caller, region)?;
        (
            HeaderValue::from_str(&tag).ok(),
            caller
                .data()
                .locale_encodings
                .find(&name, &language, &region),
        )
    } else {
        (None, None)
    };
    let locale = locale
        .map(|locale| locale.to_owned_rooted(&mut caller))
        .transpose()?;
    if let Some(response) = active(&mut caller, token) {
        response.set_locale_encoding(encoding, locale.is_none());
        response.locale = State {
            locale: Some(locale),
            language: language_header,
        };
    }
    Ok(())
}

fn guest_string(caller: &mut Caller<'_, Host>, text: Option<GuestArray>) -> Result<String> {
    Ok(guest_units(caller, text)?
        .as_deref()
        .map(String::from_utf16_lossy)
        .unwrap_or_default())
}

impl Exchange {
    fn accepts_response_locale(&mut self) -> bool {
        !self.is_committed() && !self.including()
    }
}
