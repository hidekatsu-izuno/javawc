//! Operation indices for the archive ABI's unary floating-point math import.

#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Unary {
    Acos,
    Asin,
    Atan,
    Tan,
    Cosh,
    Sinh,
    Tanh,
    Exp,
    Expm1,
    Log,
    Log10,
    Log1p,
    Cbrt,
}

impl Unary {
    pub const METHODS: [(&'static str, Self); 13] = [
        ("acos", Self::Acos),
        ("asin", Self::Asin),
        ("atan", Self::Atan),
        ("tan", Self::Tan),
        ("cosh", Self::Cosh),
        ("sinh", Self::Sinh),
        ("tanh", Self::Tanh),
        ("exp", Self::Exp),
        ("expm1", Self::Expm1),
        ("log", Self::Log),
        ("log10", Self::Log10),
        ("log1p", Self::Log1p),
        ("cbrt", Self::Cbrt),
    ];

    pub fn from_index(index: i32) -> Option<Self> {
        let index = usize::try_from(index).ok()?;
        Self::METHODS.get(index).map(|&(_, operation)| operation)
    }
}
