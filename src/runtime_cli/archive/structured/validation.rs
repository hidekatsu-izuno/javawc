//! Local JAXP schema compilation and validation. Never resolve external schema hints.
use super::*;
use fastxml::schema::{Schema, Validator};

fn input<T>(caller: &Caller<'_, T>, handle: &Handle) -> Result<Option<Vec<u8>>> {
    let mut buffer = data::<Input, _>(caller, handle)?
        .lock()
        .expect("XML input buffer");
    Ok(
        match std::mem::replace(&mut *buffer, InputData::Bytes(Vec::new())) {
            InputData::Bytes(bytes) => Some(bytes),
            InputData::Chars(chars) => String::from_utf16(&chars).ok().map(String::into_bytes),
        },
    )
}

fn compile(bytes: Vec<u8>) -> Option<Schema> {
    let tree = fastxml::Parser::from(bytes.as_slice()).parse().ok()?;
    let root = tree.get_root_element_ro().ok()?;
    if root.get_name() != "schema"
        || root.get_namespace_uri().as_deref() != Some("http://www.w3.org/2001/XMLSchema")
    {
        return None;
    }
    // Loading dependencies requires an application-supplied resolver.
    if root.get_child_nodes().iter().any(|child| {
        child.is_element() && matches!(child.get_name().as_str(), "include" | "import" | "redefine")
    }) {
        return None;
    }
    Schema::from_xsd(bytes).ok()
}

pub(super) fn link<T: 'static>(linker: &mut Linker<T>) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaCompile.name(),
        |mut caller: Caller<'_, T>, handle: Handle| {
            input(&caller, &handle)?
                .and_then(compile)
                .map(|schema| ExternRef::new(&mut caller, Arc::new(schema)))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::XmlSchemaValidate.name(),
        |caller: Caller<'_, T>, handle: Handle, schema: Handle| -> Result<i32> {
            let schema = data::<Arc<Schema>, _>(&caller, &schema)?;
            let Some(bytes) = input(&caller, &handle)? else {
                return Ok(-1);
            };
            // An explicit schema prevents fastxml from using document-supplied locations.
            Ok(
                match Validator::from(bytes.as_slice())
                    .schema(schema.clone())
                    .max_errors(1)
                    .run()
                {
                    Ok(report) => i32::from(report.is_valid()),
                    Err(_) => -1,
                },
            )
        },
    )?;
    Ok(())
}
