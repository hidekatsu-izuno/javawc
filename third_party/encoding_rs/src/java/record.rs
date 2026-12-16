pub(crate) struct Record {
    pub metadata: &'static str,
    pub runs: &'static [[u16; 2]],
    pub decode: &'static [[u16; 3]],
    pub encode: &'static [[u16; 3]],
    pub gb: &'static [[u16; 2]],
}
