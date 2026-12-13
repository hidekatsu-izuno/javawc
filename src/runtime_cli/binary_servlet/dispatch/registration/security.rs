//! Decode the full constraint snapshot before modifying the routing table.
use super::{GuestArray, Host, mapping_text};
use javawc::wasm::archive_runtime::{ServletAccess, ServletSecurityPolicy, ServletTransportPolicy};
use wasmtime::{Caller, Result, Val};

fn array(caller: &Caller<'_, Host>, value: &Val) -> Result<Option<GuestArray>> {
    match value.anyref() {
        Some(Some(reference)) => reference.as_array(caller),
        _ => Ok(None),
    }
}

pub(super) fn decode(
    caller: &mut Caller<'_, Host>,
    input: GuestArray,
) -> Result<Option<(ServletSecurityPolicy, ServletTransportPolicy)>> {
    let rows: Vec<_> = input.elems(&mut *caller)?.collect();
    if rows.is_empty() {
        return Ok(None);
    }
    let mut access = ServletSecurityPolicy {
        default_access: ServletAccess::Denied(true),
        methods: Vec::new(),
    };
    let mut transport = ServletTransportPolicy {
        default_access: false,
        methods: Vec::new(),
    };
    for (index, row) in rows.iter().enumerate() {
        let Some(row) = array(caller, row)? else {
            return Ok(None);
        };
        let fields: Vec<_> = row.elems(&mut *caller)?.collect();
        let [method, semantic, guarantee, allowed] = fields.as_slice() else {
            return Ok(None);
        };
        let deny = match mapping_text(caller, semantic)?.as_deref() {
            Some("DENY") => true,
            Some("PERMIT") => false,
            _ => return Ok(None),
        };
        let secure = match mapping_text(caller, guarantee)?.as_deref() {
            Some("CONFIDENTIAL") => true,
            Some("NONE") => false,
            _ => return Ok(None),
        };
        let mut roles = Vec::new();
        if let Some(allowed) = array(caller, allowed)? {
            let values: Vec<_> = allowed.elems(&mut *caller)?.collect();
            for value in values {
                let Some(role) = mapping_text(caller, &value)? else {
                    return Ok(None);
                };
                if deny || role.is_empty() || role.contains('\0') {
                    return Ok(None);
                }
                roles.push(role);
            }
        } else if !matches!(allowed.anyref(), Some(None)) {
            return Ok(None);
        }
        let rule = if roles.is_empty() {
            ServletAccess::Denied(deny)
        } else {
            ServletAccess::Roles(roles)
        };
        if index == 0 {
            if !matches!(method.anyref(), Some(None)) {
                return Ok(None);
            }
            access.default_access = rule;
            transport.default_access = secure;
        } else {
            let Some(name) = mapping_text(caller, method)? else {
                return Ok(None);
            };
            if name.is_empty() || access.methods.iter().any(|(other, _)| other == &name) {
                return Ok(None);
            }
            access.methods.push((name.clone(), rule));
            transport.methods.push((name, secure));
        }
    }
    Ok(Some((access, transport)))
}
