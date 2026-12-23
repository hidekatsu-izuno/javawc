//! Decode the variable-length altMetafactory argument list without allocating
//! arrays of the user-supplied counts. Bootstrap constants must be resolved
//! before a decoding failure becomes observable by the Java caller.
use super::{BRIDGES, Builtin, ClassFile, Literal, MARKERS, Number, SERIALIZABLE};

#[derive(Default)]
pub(super) struct Alternate<'a> {
    pub markers: &'a [u16],
    pub bridges: &'a [u16],
    pub serializable: bool,
}

const METHOD_TYPE: &str = "java.lang.invoke.MethodType";
const METHOD_HANDLE: &str = "java.lang.invoke.MethodHandle";
const INTEGER: &str = "java.lang.Integer";
const CLASS: &str = "java.lang.Class";

#[derive(Debug)]
pub(super) enum Invalid {
    Pool(anyhow::Error),
    Missing(usize),
    Wrong(&'static str, &'static str),
    Negative(i32),
    ShortArray(usize, usize),
    Store(&'static str),
    Trailing,
}

impl From<anyhow::Error> for Invalid {
    fn from(error: anyhow::Error) -> Self {
        Self::Pool(error)
    }
}

impl Invalid {
    pub fn cause(self, release: u16) -> anyhow::Result<(Builtin, Option<String>)> {
        use Invalid::*;
        if release >= 17 {
            let message = match self {
                Pool(error) => return Err(error),
                Missing(_) | ShortArray(..) => "missing argument",
                Wrong(..) | Store(_) => "argument has wrong type",
                Negative(_) => "negative argument count",
                Trailing => "too many arguments",
            };
            return Ok((Builtin::IllegalArgumentException, Some(message.into())));
        }
        // Java 8 and 11 used casts and System.arraycopy for the two groups.
        let legacy = release == 8;
        Ok(match self {
            Pool(error) => return Err(error),
            Missing(i) => (Builtin::ArrayIndexOutOfBoundsException, Some(if legacy {
                i.to_string()
            } else {
                format!("Index {i} out of bounds for length {i}")
            })),
            Wrong(from, to) => (Builtin::ClassCastException, Some(if legacy {
                format!("{from} cannot be cast to {to}")
            } else {
                format!("class {from} cannot be cast to class {to} ({from} and {to} are in module java.base of loader 'bootstrap')")
            })),
            Negative(n) => (Builtin::NegativeArraySizeException, (!legacy).then(|| n.to_string())),
            ShortArray(end, len) => (Builtin::ArrayIndexOutOfBoundsException, (!legacy).then(|| format!(
                "arraycopy: last source index {end} out of bounds for object array[{len}]"
            ))),
            Store(to) => (Builtin::ArrayStoreException, (!legacy).then(|| format!(
                "arraycopy: element type mismatch: can not cast one of the elements of java.lang.Object[] to the type of the destination array, {to}"
            ))),
            Trailing => unreachable!("legacy metafactories ignore trailing arguments"),
        })
    }
}

struct Cursor<'a> {
    file: &'a ClassFile,
    args: &'a [u16],
    position: usize,
    release: u16,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, expected: &'static str) -> Result<Option<i32>, Invalid> {
        let &index = self
            .args
            .get(self.position)
            .ok_or(Invalid::Missing(self.position))?;
        self.position += 1;
        let (actual, value) = if self.file.is_method_handle_constant(index)? {
            (METHOD_HANDLE, None)
        } else if self.file.method_type_constant(index)?.is_some() {
            (METHOD_TYPE, None)
        } else {
            match self.file.literal(index)? {
                Literal::Class(_) => (CLASS, None),
                Literal::String(_) => ("java.lang.String", None),
                Literal::Number(Number::Int(v)) => (INTEGER, Some(v)),
                Literal::Number(Number::Long(_)) => ("java.lang.Long", None),
                Literal::Number(Number::Float(_)) => ("java.lang.Float", None),
                Literal::Number(Number::Double(_)) => ("java.lang.Double", None),
            }
        };
        if actual != expected {
            return Err(Invalid::Wrong(actual, expected));
        }
        Ok(value)
    }

    fn integer(&mut self) -> Result<i32, Invalid> {
        Ok(self.take(INTEGER)?.expect("integer constant"))
    }

    fn group(&mut self, expected: &'static str) -> Result<&'a [u16], Invalid> {
        let n = self.integer()?;
        if n < 0 {
            return Err(Invalid::Negative(n));
        }
        let start = self.position;
        let end = start + n as usize;
        if self.release < 17 && end > self.args.len() {
            return Err(Invalid::ShortArray(end, self.args.len()));
        }
        for _ in start..end {
            if let Err(error) = self.take(expected) {
                return Err(
                    if self.release < 17 && matches!(error, Invalid::Wrong(..)) {
                        Invalid::Store(expected)
                    } else {
                        error
                    },
                );
            }
        }
        Ok(&self.args[start..end])
    }
}

pub(super) fn parse<'a>(
    file: &'a ClassFile,
    args: &'a [u16],
    release: u16,
) -> Result<Alternate<'a>, Invalid> {
    let mut cursor = Cursor {
        file,
        args,
        position: 0,
        release,
    };
    cursor.take(METHOD_TYPE)?;
    cursor.take(METHOD_HANDLE)?;
    cursor.take(METHOD_TYPE)?;
    let flags = cursor.integer()?;
    // Only the three defined bits consume arguments.
    let mut result = Alternate {
        serializable: flags & SERIALIZABLE != 0,
        ..Default::default()
    };
    if flags & MARKERS != 0 {
        result.markers = cursor.group(CLASS)?;
    }
    if flags & BRIDGES != 0 {
        result.bridges = cursor.group(METHOD_TYPE)?;
    }
    if release >= 17 && cursor.position < args.len() {
        return Err(Invalid::Trailing);
    }
    Ok(result)
}
