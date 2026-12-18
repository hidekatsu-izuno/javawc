//! JSSE names shared by guest policy evaluation and OpenSSL configuration.
//! Order follows the JSSE preference list for the algorithms supported here.
//! A configured name is always one token, never an OpenSSL list expression.

pub struct Group {
    pub name: &'static str,
    pub openssl: &'static str,
    pub algorithm: &'static str,
}

const fn group(name: &'static str, openssl: &'static str, algorithm: &'static str) -> Group {
    Group {
        name,
        openssl,
        algorithm,
    }
}

pub const GROUPS: &[Group] = &[
    group("x25519", "X25519", "XDH"),
    group("secp256r1", "P-256", "EC"),
    group("secp384r1", "P-384", "EC"),
    group("secp521r1", "P-521", "EC"),
    group("x448", "X448", "XDH"),
    group("ffdhe2048", "ffdhe2048", "DiffieHellman"),
    group("ffdhe3072", "ffdhe3072", "DiffieHellman"),
    group("ffdhe4096", "ffdhe4096", "DiffieHellman"),
    group("ffdhe6144", "ffdhe6144", "DiffieHellman"),
    group("ffdhe8192", "ffdhe8192", "DiffieHellman"),
];

// Public RFC 7919 domain parameters, exported with
// openssl genpkey -genparam -algorithm DH -pkeyopt group:ffdhe<bits>.
// Both the JSSE policy callback and TLS 1.2 server use the same group.
pub const FFDHE: &[(&str, &[u8])] = &[
    ("ffdhe2048", include_bytes!("ffdhe/2048.pem")),
    ("ffdhe3072", include_bytes!("ffdhe/3072.pem")),
    ("ffdhe4096", include_bytes!("ffdhe/4096.pem")),
    ("ffdhe6144", include_bytes!("ffdhe/6144.pem")),
    ("ffdhe8192", include_bytes!("ffdhe/8192.pem")),
];

pub struct Scheme {
    pub name: &'static str,
    pub key: &'static str,
    pub algorithm: &'static str,
}

const fn scheme(name: &'static str, key: &'static str, algorithm: &'static str) -> Scheme {
    Scheme {
        name,
        key,
        algorithm,
    }
}

pub const SCHEMES: &[Scheme] = &[
    scheme("ecdsa_secp256r1_sha256", "EC", "SHA256withECDSA"),
    scheme("ecdsa_secp384r1_sha384", "EC", "SHA384withECDSA"),
    scheme("ecdsa_secp521r1_sha512", "EC", "SHA512withECDSA"),
    scheme("ed25519", "EdDSA", "Ed25519"),
    scheme("ed448", "EdDSA", "Ed448"),
    scheme("rsa_pss_rsae_sha256", "RSA", "RSASSA-PSS"),
    scheme("rsa_pss_rsae_sha384", "RSA", "RSASSA-PSS"),
    scheme("rsa_pss_rsae_sha512", "RSA", "RSASSA-PSS"),
    scheme("rsa_pss_pss_sha256", "RSASSA-PSS", "RSASSA-PSS"),
    scheme("rsa_pss_pss_sha384", "RSASSA-PSS", "RSASSA-PSS"),
    scheme("rsa_pss_pss_sha512", "RSASSA-PSS", "RSASSA-PSS"),
    scheme("rsa_pkcs1_sha256", "RSA", "SHA256withRSA"),
    scheme("rsa_pkcs1_sha384", "RSA", "SHA384withRSA"),
    scheme("rsa_pkcs1_sha512", "RSA", "SHA512withRSA"),
];

pub const LEGACY_SCHEMES: &[Scheme] = &[
    scheme("rsa_pkcs1_sha1", "RSA", "SHA1withRSA"),
    scheme("ecdsa_sha1", "EC", "SHA1withECDSA"),
];
