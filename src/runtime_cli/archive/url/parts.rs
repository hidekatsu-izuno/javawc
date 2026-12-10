//! Component constructors keep the host and file supplied by the caller.

use super::*;

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        MODULE,
        Import::UrlConstructParts.name(),
        |caller: Caller<'_, T>,
         protocol: Option<GuestArray>,
         host: Option<GuestArray>,
         port: i32,
         file: Option<GuestArray>,
         template: GuestArray,
         release: i32| {
            construct(
                caller,
                (protocol, host, port, file),
                template,
                release,
                false,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        Import::UrlConstructPartsWithHandler.name(),
        |caller: Caller<'_, T>,
         protocol: Option<GuestArray>,
         host: Option<GuestArray>,
         port: i32,
         file: Option<GuestArray>,
         template: GuestArray,
         release: i32,
         custom_handler: i32| {
            construct(
                caller,
                (protocol, host, port, file),
                template,
                release,
                custom_handler != 0,
            )
        },
    )?;
    Ok(())
}

type Input = (
    Option<GuestArray>,
    Option<GuestArray>,
    i32,
    Option<GuestArray>,
);
type Output = (
    i32,
    Option<GuestArray>,
    Option<GuestArray>,
    Option<GuestArray>,
    Option<GuestArray>,
    Option<GuestArray>,
    Option<GuestArray>,
    Option<GuestArray>,
    Option<GuestArray>,
    i32,
);

fn construct<T>(
    mut caller: Caller<'_, T>,
    (protocol, host, port, file): Input,
    template: GuestArray,
    release: i32,
    custom_handler: bool,
) -> Result<Output> {
    let mut text =
        |array: Option<GuestArray>| array.map(|value| string(&mut caller, &value)).transpose();
    let protocol = text(protocol)?;
    let host = text(host)?;
    let file = text(file)?;
    let (status, port, values) = match assemble(protocol, host, port, file, release, custom_handler)
    {
        Ok((port, values)) => (0, port, values),
        Err((status, detail)) => (
            status,
            -1,
            [detail, None, None, None, None, None, None, None],
        ),
    };
    let mut chars = |value: Option<String>| {
        value
            .map(|value| char_array(&mut caller, &template, value.encode_utf16()))
            .transpose()
    };
    let [
        external,
        protocol,
        host,
        authority,
        path,
        file,
        query,
        reference,
    ] = values;
    Ok((
        status,
        chars(external)?,
        chars(protocol)?,
        chars(host)?,
        chars(authority)?,
        chars(path)?,
        chars(file)?,
        chars(query)?,
        chars(reference)?,
        port,
    ))
}

type Components = [Option<String>; 8];
type Failure = (i32, Option<String>);

fn assemble(
    protocol: Option<String>,
    host: Option<String>,
    port: i32,
    file: Option<String>,
    release: i32,
    custom_handler: bool,
) -> std::result::Result<(i32, Components), Failure> {
    let protocol = protocol.ok_or_else(|| null("equals(Object)", "protocol", 1, release))?;
    let protocol = protocol.to_ascii_lowercase();
    let port = if host.is_none() { -1 } else { port };
    if port < -1 {
        return Err(malformed(format!("Invalid port number :{port}")));
    }

    let file = file.ok_or_else(|| null("indexOf(int)", "file", 4, release))?;
    let (file, reference) = file
        .split_once('#')
        .map_or((file.as_str(), None), |(file, value)| (file, Some(value)));
    let (path, query) = file
        .rsplit_once('?')
        .map_or((file, None), |(path, value)| (path, Some(value)));
    if !custom_handler
        && !matches!(
            protocol.as_str(),
            "file" | "ftp" | "http" | "https" | "jar" | "mailto"
        )
        && !(protocol == "jrt" && release >= 9)
    {
        return Err(malformed(format!("unknown protocol: {protocol}")));
    }
    let host = host.map(|host| {
        if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host
        }
    });
    if !custom_handler && let Some(host) = &host {
        validate_host(host, release)?;
    }
    if !custom_handler
        && protocol == "jar"
        && file
            .get(..4)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("jar:"))
    {
        return Err(malformed("Nested JAR URLs are not supported".into()));
    }

    let authority = host.as_ref().map(|host| {
        if port == -1 {
            host.clone()
        } else {
            format!("{host}:{port}")
        }
    });
    let mut external = format!("{protocol}:");
    if let Some(authority) = authority
        .as_deref()
        .filter(|authority| !authority.is_empty())
    {
        external.push_str("//");
        external.push_str(authority);
    }
    external.push_str(file);
    if let Some(reference) = reference {
        external.push('#');
        external.push_str(reference);
    }
    Ok((
        port,
        [
            Some(external),
            Some(protocol),
            host,
            authority,
            Some(path.into()),
            Some(file.into()),
            query.map(str::to_owned),
            reference.map(str::to_owned),
        ],
    ))
}

fn validate_host(host: &str, release: i32) -> std::result::Result<(), Failure> {
    let invalid = if release < 21 {
        host.chars().find(|&character| character == '/')
    } else {
        if host.starts_with('[') {
            let address = host
                .strip_prefix('[')
                .and_then(|host| host.strip_suffix(']'))
                .map(|host| host.split('%').next().unwrap_or_default());
            if !address.is_some_and(|host| host.parse::<Ipv6Addr>().is_ok()) {
                return Err(malformed("Unrecognized IPv6 address format".into()));
            }
            return Ok(());
        }
        host.chars().find(|&character| {
            character.is_ascii_control()
                || matches!(character, ' ' | '/' | '#' | '@' | '?' | '\\' | '[' | ']')
        })
    };
    if let Some(character) = invalid {
        return Err(malformed(format!(
            "Illegal character found in host: '{character}'"
        )));
    }
    Ok(())
}

fn malformed(detail: String) -> Failure {
    (1, Some(detail))
}

fn null(method: &str, name: &str, argument: u32, release: i32) -> Failure {
    let label = match release {
        17 => Some(format!("<parameter{argument}>")),
        21.. => Some(name.to_owned()),
        _ => None,
    };
    (
        2,
        label.map(|label| format!("Cannot invoke \"String.{method}\" because \"{label}\" is null")),
    )
}
