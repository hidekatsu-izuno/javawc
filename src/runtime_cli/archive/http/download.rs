//! Content-Disposition filenames for HttpClient's file download handler.

use std::borrow::Cow;

use javawc::wasm::archive_runtime::{Import, MODULE};
use wasmtime::{Caller, Linker, Result};

use super::{GuestArray, char_array, first_header, headers, string, units};
use crate::runtime_cli::archive::{Runtime, filesystem::download_directory_error};

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::CheckHttpDownloadDirectory.name(),
        move |mut caller: Caller<'_, T>, path: GuestArray| {
            let text = units(&mut caller, &path)?;
            download_directory_error(runtime(caller.data_mut()), &text)
                .map(|prefix| char_array(&mut caller, &path, prefix.encode_utf16().chain(text)))
                .transpose()
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::HttpDownloadFilename.name(),
        move |mut caller: Caller<'_, T>,
              headers: GuestArray,
              directory: GuestArray,
              status: i32,
              release: i32| {
            let disposition = first_header(&mut caller, &headers, "Content-Disposition")?
                .map(|value| string(&mut caller, &value))
                .transpose()?;
            let in_directory = directory.len(&caller)? != 0;
            let name = filename(disposition.as_deref()).and_then(|name| {
                // A basename resolved against an empty UnixPath does not start with it.
                if in_directory {
                    Ok(name)
                } else {
                    Err(FilenameError::Header(
                        format!("Resulting file, {name}, outside of given directory").into(),
                    ))
                }
            });
            match name {
                Ok(name) => Ok((
                    Some(char_array(&mut caller, &directory, name.encode_utf16())?),
                    None,
                )),
                Err(error) => {
                    let message =
                        error_message(error, status, release, runtime, &mut caller, &headers)?;
                    Ok((None, Some(char_array(&mut caller, &directory, message)?)))
                }
            }
        },
    )?;
    Ok(())
}

#[derive(Debug)]
enum FilenameError {
    Header(Cow<'static, str>),
    Value(Cow<'static, str>),
}

fn error_message<T>(
    error: FilenameError,
    status: i32,
    release: i32,
    runtime: fn(&mut T) -> &mut Runtime,
    caller: &mut Caller<'_, T>,
    headers: &GuestArray,
) -> Result<Vec<u16>> {
    let message = match error {
        FilenameError::Header(message) => message,
        FilenameError::Value(message) => return Ok(message.encode_utf16().collect()),
    };
    let include_headers = release < 25
        || runtime(caller.data_mut())
            .properties
            .get("jdk.includeInExceptions")
            .is_none_or(|property| {
                property.split(',').any(|value| {
                    let value = value.trim();
                    value.eq_ignore_ascii_case("hostInfo")
                        || value.eq_ignore_ascii_case("hostInfoExclSocket")
                })
            });
    let mut text: Vec<u16> = format!("{message} in response [{status}")
        .encode_utf16()
        .collect();
    if include_headers {
        text.extend(", ".encode_utf16());
        text.extend(headers::text(caller, headers, release)?);
    }
    text.push(u16::from(b']'));
    Ok(text)
}

fn filename(disposition: Option<&str>) -> std::result::Result<String, FilenameError> {
    const PREFIX: &str = "attachment;";
    let disposition = disposition.ok_or(FilenameError::Header(
        "No Content-Disposition header".into(),
    ))?;
    let parameters = disposition
        .split_at_checked(PREFIX.len())
        .filter(|(prefix, _)| prefix.eq_ignore_ascii_case(PREFIX))
        .map(|(_, parameters)| parameters)
        .ok_or(FilenameError::Header(
            "Unknown Content-Disposition type".into(),
        ))?;
    let spaces = [' ', '\t', '\n', '\u{000b}', '\u{000c}', '\r'];
    let value = parameters
        .to_ascii_lowercase()
        .match_indices("filename")
        .find_map(|(start, name)| {
            parameters[start + name.len()..]
                .trim_start_matches(spaces)
                .strip_prefix('=')
        })
        .ok_or(FilenameError::Header(
            "Bad Content-Disposition filename parameter".into(),
        ))?
        .trim_start_matches(spaces);
    let value = if let Some(quoted) = value.strip_prefix('"') {
        Cow::Owned(quoted_string(quoted)?)
    } else {
        Cow::Borrowed(token(value)?)
    };
    let name = value
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim_matches(|ch| ch <= ' ');
    if matches!(name, "." | ".." | "" | "~" | "|") {
        return Err(FilenameError::Header(
            format!("Prohibited Content-Disposition filename parameter:{name}").into(),
        ));
    }
    Ok(name.into())
}

fn quoted_string(value: &str) -> std::result::Result<String, FilenameError> {
    let mut chars = value.chars();
    let mut name = String::new();
    while let Some(ch) = chars.next() {
        if ch == '"' {
            return Ok(name);
        }
        let ch = if ch == '\\' {
            chars
                .next()
                .ok_or(FilenameError::Value("Invalid quoted string".into()))?
        } else {
            ch
        };
        if ch <= '\u{001f}' {
            return Err(FilenameError::Value("Illegal character".into()));
        }
        name.push(ch);
    }
    Err(FilenameError::Value("Invalid quoted string".into()))
}

fn token(value: &str) -> std::result::Result<&str, FilenameError> {
    let value = value.split(';').next().unwrap_or("");
    let mut whitespace = false;
    for ch in value.chars() {
        if matches!(ch, ' ' | '\t') {
            whitespace = true;
        } else if whitespace {
            return Err(FilenameError::Value(
                "whitespace must be followed by a semicolon".into(),
            ));
        } else if !ch.is_ascii_graphic() || "()<@>,;:\\\"/[]?={}".contains(ch) {
            return Err(FilenameError::Value(
                format!("{ch} is not allowed in a token").into(),
            ));
        }
    }
    Ok(value.trim_end_matches([' ', '\t']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tokens_and_quoted_basenames() {
        for (header, name) in [
            ("aTTachmEnt; filename = a.txt \t; next=yes", "a.txt"),
            (r#"attachment; filename="../a;b.txt""#, "a;b.txt"),
            (r#"attachment; filename="C:\\temp\\a.txt""#, "a.txt"),
            (r#"attachment; filename="prefix/a\"b.txt""#, "a\"b.txt"),
            ("attachment; filename*=UTF-8''name; filename=plain", "plain"),
        ] {
            assert_eq!(filename(Some(header)).unwrap(), name);
        }
    }

    #[test]
    fn rejects_malformed_and_special_filenames() {
        for header in [
            "attachment; filename*=UTF-8''file",
            "attachment; filename=../secret",
            "attachment; filename=a b",
            r#"attachment; filename="../..""#,
            r#"attachment; filename="incomplete"#,
        ] {
            assert!(filename(Some(header)).is_err(), "{header}");
        }
        assert!(matches!(filename(None), Err(FilenameError::Header(message))
            if message == "No Content-Disposition header"));
    }
}
