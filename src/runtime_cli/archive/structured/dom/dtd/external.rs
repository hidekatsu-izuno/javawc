//! The guest resolves the external subset between two calls. No buffer or
//! tree locks are held while Java code runs.
use super::super::super::{Input, InputData, result, string, xml_input};
use super::*;
use std::io::Read;

fn decode(input: &InputData, label: Option<&str>) -> Option<(String, Option<String>)> {
    match input {
        InputData::Chars(chars) => Some((String::from_utf16(chars).ok()?, None)),
        InputData::Bytes(bytes) => {
            let mut chunks = bytes.chunks(16384);
            let mut stream = xml_input::Input::new(xml_input::Mode::Sax, false, label, || {
                Ok(chunks.next().unwrap_or_default().to_vec())
            })
            .ok()?;
            let mut text = String::new();
            stream.read_to_string(&mut text).ok()?;
            Some((text, Some(label.unwrap_or(stream.encoding()).to_owned())))
        }
    }
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::XmlDtdIds.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         label: Option<GuestArray>,
         uri: Option<GuestArray>,
         template: GuestArray| {
            let label = label.map(|v| string(&mut caller, &v)).transpose()?;
            let base = uri.map(|v| string(&mut caller, &v)).transpose()?;
            let header = {
                let input = data::<Input, _>(&caller, &handle)?
                    .lock()
                    .expect("XML input");
                match &*input {
                    InputData::Bytes(bytes)
                        if label.is_none() && std::str::from_utf8(bytes).is_ok() =>
                    {
                        header(bytes, false)
                    }
                    _ => decode(&input, label.as_deref())
                        .and_then(|(text, _)| header(text.as_bytes(), false)),
                }
            };
            let Some((dt, _, _)) = header else {
                return Ok((None, None, None));
            };
            let Some(system) = dt.system else {
                return Ok((None, None, None));
            };
            let absolute = base
                .as_deref()
                .and_then(|base| url::Url::parse(base).ok())
                .and_then(|base| base.join(&system).ok())
                .map(String::from);
            let mut chars = |s: &str| char_array(&mut caller, &template, s.encode_utf16());
            Ok((
                dt.public.as_deref().map(&mut chars).transpose()?,
                Some(chars(&system)?),
                Some(chars(absolute.as_deref().unwrap_or(&system))?),
            ))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlParseResolved.name(),
        |mut caller: Caller<'_, T>,
         handle: Handle,
         flags: i32,
         label: Option<GuestArray>,
         uri: Option<GuestArray>,
         external: Handle,
         encoding: Option<GuestArray>| {
            let uri = uri.map(|v| string(&mut caller, &v)).transpose()?;
            let mut read = |h: &Handle, label: Option<GuestArray>| -> Result<_> {
                let label = label.map(|v| string(&mut caller, &v)).transpose()?;
                let input = std::mem::replace(
                    &mut *data::<Input, _>(&caller, h)?.lock().expect("XML input"),
                    InputData::Bytes(Vec::new()),
                );
                Ok(decode(&input, label.as_deref()))
            };
            let main = read(&handle, label)?;
            let dtd = read(&external, encoding)?;
            let node = main.zip(dtd).and_then(|((text, encoding), (subset, _))| {
                let xml = super::super::parse_text_with_subset(&text, flags, Some(External::Supplied(&subset)))?;
                xml.set_document_uri(uri);
                if let Some(label) = encoding {
                    xml.from_input_encoding(label);
                }
                Some(Node::Xml(xml))
            });
            result(&mut caller, node)
        },
    )?;
    Ok(())
}
