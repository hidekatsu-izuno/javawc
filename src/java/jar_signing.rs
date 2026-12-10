//! Authenticate signed JAR metadata and track entry verification at EOF.

use std::collections::BTreeMap;

use crate::wasm::archive_runtime::jar_manifest::{Parser, Record};
use openssl::{
    base64::decode_block,
    hash::{Hasher, MessageDigest},
    pkcs7::{Pkcs7, Pkcs7Flags},
    stack::Stack,
    x509::{X509, store::X509StoreBuilder},
};

mod source;

#[derive(Debug)]
pub enum Error {
    Metadata,
    Manifest,
    EntryDigest,
}

type Attributes = BTreeMap<String, String>;

struct Manifest {
    main: Attributes,
    entries: BTreeMap<String, Attributes>,
}

#[derive(Clone)]
struct Digest {
    algorithm: MessageDigest,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Digests {
    present: bool,
    supported: Vec<Digest>,
}

impl Digests {
    fn unavailable(&self) -> bool {
        self.present && self.supported.is_empty()
    }
}

pub struct SignedEntry {
    digests: Vec<Digest>,
    pub signers: Vec<Vec<X509>>,
}

pub struct Plan {
    entries: BTreeMap<String, SignedEntry>,
}

pub struct Reader {
    digests: Vec<(Hasher, Vec<u8>)>,
}

#[derive(Default)]
struct SignatureFiles<'a> {
    metadata: Option<&'a [u8]>,
    pending_blocks: Vec<&'a [u8]>,
}

impl Reader {
    pub fn update(&mut self, bytes: &[u8]) -> Result<(), Error> {
        for (hasher, _) in &mut self.digests {
            hasher.update(bytes).map_err(|_| Error::EntryDigest)?;
        }
        Ok(())
    }

    pub fn finish(&mut self) -> Result<(), Error> {
        for (hasher, expected) in &mut self.digests {
            let actual = hasher.finish().map_err(|_| Error::EntryDigest)?;
            if actual.as_ref() != expected {
                return Err(Error::EntryDigest);
            }
        }
        Ok(())
    }
}

impl Manifest {
    fn parse(bytes: &[u8], release: u16) -> Result<Self, Error> {
        let mut parser = Parser::new(release);
        parser.push(bytes, true);
        let mut main = Attributes::new();
        let mut entries = BTreeMap::<String, Attributes>::new();
        let mut section: Option<String> = None;
        loop {
            match parser.record() {
                Record::Attribute(name, value) => {
                    let attributes = match &section {
                        Some(section) => entries.entry(section.clone()).or_default(),
                        None => &mut main,
                    };
                    attributes.insert(name.to_ascii_lowercase(), value);
                }
                Record::Section(name) => section = Some(entry_name(&name).to_owned()),
                Record::End => return Ok(Self { main, entries }),
                Record::Invalid(_) | Record::NeedInput => return Err(Error::Metadata),
            }
        }
    }
}

fn entry_name(name: &str) -> &str {
    let name = name.strip_prefix("./").unwrap_or(name);
    name.strip_prefix('/').unwrap_or(name)
}

fn digests(attributes: &Attributes, suffix: &str, release: u16) -> Result<Digests, Error> {
    let mut digests = Digests::default();
    for (key, base64) in attributes {
        let Some(name) = key.strip_suffix(suffix) else {
            continue;
        };
        digests.present = true;
        let algorithm = match name {
            "sha-224" | "sha224" => MessageDigest::sha224(),
            "sha-256" | "sha256" => MessageDigest::sha256(),
            "sha-384" | "sha384" => MessageDigest::sha384(),
            "sha-512" | "sha512" => MessageDigest::sha512(),
            "sha3-224" if release >= 9 => MessageDigest::sha3_224(),
            "sha3-256" if release >= 9 => MessageDigest::sha3_256(),
            "sha3-384" if release >= 9 => MessageDigest::sha3_384(),
            "sha3-512" if release >= 9 => MessageDigest::sha3_512(),
            _ => continue,
        };
        let bytes = decode_block(base64).map_err(|_| Error::Metadata)?;
        if bytes.len() != algorithm.size() {
            return Err(Error::Metadata);
        }
        digests.supported.push(Digest { algorithm, bytes });
    }
    Ok(digests)
}

impl SignedEntry {
    pub fn reader(&self) -> Result<Reader, Error> {
        let digests = self
            .digests
            .iter()
            .map(|digest| {
                Ok((
                    Hasher::new(digest.algorithm).map_err(|_| Error::Metadata)?,
                    digest.bytes.clone(),
                ))
            })
            .collect::<Result<_, Error>>()?;
        Ok(Reader { digests })
    }
}

impl Plan {
    pub fn load<R: std::io::Read + std::io::Seek>(
        archive: &mut zip::ZipArchive<R>,
        release: u16,
    ) -> Result<Self, Error> {
        source::load(archive, release)
    }

    pub fn from_metadata_files(
        manifest: Option<&[u8]>,
        files: &[(String, Vec<u8>)],
        release: u16,
    ) -> Result<Self, Error> {
        let mut signatures = BTreeMap::<&str, SignatureFiles<'_>>::new();
        let mut pairs = Vec::new();
        // A signer becomes available when both its file and block arrive.
        // Preserve that order for the Java certificate and signer arrays.
        for (file, bytes) in files {
            let Some((stem, suffix)) = file.rsplit_once('.') else {
                continue;
            };
            let files = signatures.entry(stem).or_default();
            if suffix == "SF" {
                if files.metadata.replace(bytes).is_some() {
                    return Err(Error::Metadata);
                }
                pairs.extend(
                    files
                        .pending_blocks
                        .drain(..)
                        .map(|block| (bytes.as_slice(), block)),
                );
            } else if let Some(metadata) = files.metadata {
                pairs.push((metadata, bytes.as_slice()));
            } else {
                files.pending_blocks.push(bytes);
            }
        }
        if pairs.is_empty() {
            return Ok(Self {
                entries: BTreeMap::new(),
            });
        }
        Self::build(manifest.ok_or(Error::Manifest)?, pairs, release)
    }

    fn build<'a>(
        manifest: &[u8],
        blocks: impl IntoIterator<Item = (&'a [u8], &'a [u8])>,
        release: u16,
    ) -> Result<Self, Error> {
        let entries = Manifest::parse(manifest, release)?.entries;
        let mut authenticated = BTreeMap::<String, SignedEntry>::new();
        for (metadata, block) in blocks {
            let Some(signers) = verify_block(metadata, block, release)? else {
                continue;
            };
            let signature = Manifest::parse(metadata, release)?;
            if signature.main.get("signature-version").map(String::as_str) != Some("1.0") {
                return Err(Error::Metadata);
            }
            if !verify_manifest(manifest, &signature, release)? {
                continue;
            }
            for name in signature.entries.keys() {
                let entry = entries.get(name).ok_or(Error::Manifest)?;
                let digests = digests(entry, "-digest", release)?.supported;
                if digests.is_empty() {
                    continue;
                }
                let authenticated =
                    authenticated
                        .entry(name.clone())
                        .or_insert_with(|| SignedEntry {
                            digests,
                            signers: Vec::new(),
                        });
                for signer in &signers {
                    if !authenticated.signers.contains(signer) {
                        authenticated.signers.push(signer.clone());
                    }
                }
            }
        }
        Ok(Self {
            entries: authenticated,
        })
    }

    pub fn entry(&self, name: &str) -> Option<&SignedEntry> {
        self.entries.get(entry_name(name))
    }

    pub(crate) fn verify(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        if let Some(entry) = self.entry(name) {
            let mut verifier = entry.reader()?;
            verifier.update(bytes)?;
            verifier.finish()?;
        }
        Ok(())
    }
}

fn verify_manifest(bytes: &[u8], signature: &Manifest, release: u16) -> Result<bool, Error> {
    let full = digests(&signature.main, "-digest-manifest", release)?;
    if full.unavailable() {
        return Ok(false);
    }
    if full
        .supported
        .iter()
        .any(|digest| digest_matches(digest, std::iter::once(bytes)))
    {
        return Ok(true);
    }
    let raw = manifest_sections(bytes, release)?;
    let main = digests(&signature.main, "-digest-manifest-main-attributes", release)?;
    if main.unavailable() {
        return Ok(false);
    }
    if main
        .supported
        .iter()
        .any(|digest| !digest_matches(digest, std::iter::once(raw.main)))
    {
        return Err(Error::Manifest);
    }
    for (name, metadata) in &signature.entries {
        let digests = digests(metadata, "-digest", release)?;
        if digests.unavailable() {
            return Ok(false);
        }
        let sections = raw.entries.get(name).ok_or(Error::Manifest)?;
        if digests.supported.is_empty()
            || digests.supported.iter().any(|digest| {
                !digest_matches(digest, sections.iter().map(|section| section.0))
                    && !digest_matches(digest, sections.iter().map(|section| section.1))
            })
        {
            return Err(Error::Manifest);
        }
    }
    Ok(true)
}

fn digest_matches<'a>(digest: &Digest, chunks: impl IntoIterator<Item = &'a [u8]>) -> bool {
    let Ok(mut hasher) = Hasher::new(digest.algorithm) else {
        return false;
    };
    for bytes in chunks {
        if hasher.update(bytes).is_err() {
            return false;
        }
    }
    hasher
        .finish()
        .is_ok_and(|actual| actual.as_ref() == digest.bytes)
}

struct RawSections<'a> {
    main: &'a [u8],
    entries: BTreeMap<String, Vec<(&'a [u8], &'a [u8])>>,
}

fn manifest_sections(bytes: &[u8], release: u16) -> Result<RawSections<'_>, Error> {
    let mut sections = Vec::new();
    let mut start = 0;
    let mut line = 0;
    while line < bytes.len() {
        let length = bytes[line..]
            .iter()
            .position(|value| matches!(value, b'\r' | b'\n'));
        let Some(length) = length else { break };
        let end = line + length;
        let newline = if bytes[end..].starts_with(b"\r\n") {
            2
        } else {
            1
        };
        if end == line && (start < line || sections.is_empty()) {
            sections.push((&bytes[start..end + newline], &bytes[start..line]));
            start = end + newline;
        } else if end == line {
            start = end + newline;
        }
        line = end + newline;
    }
    if start < bytes.len() {
        sections.push((&bytes[start..], &bytes[start..]));
    }
    let Some(((main, _), sections)) = sections.split_first() else {
        return Err(Error::Manifest);
    };
    let mut entries = BTreeMap::<_, Vec<_>>::new();
    for &(full, short) in sections {
        let section = Manifest::parse(short, release)?;
        let name = section.main.get("name").ok_or(Error::Manifest)?;
        entries
            .entry(entry_name(name).to_owned())
            .or_default()
            .push((full, short));
    }
    Ok(RawSections { main, entries })
}

fn verify_block(
    data: &[u8],
    signature: &[u8],
    release: u16,
) -> Result<Option<Vec<Vec<X509>>>, Error> {
    let block = Pkcs7::from_der(signature).map_err(|_| Error::Metadata)?;
    let signed = block.signed().ok_or(Error::Metadata)?;
    if !supported_signer_digests(&block, release)? {
        return Ok(None);
    }
    let certificates = Stack::new().map_err(|_| Error::Metadata)?;
    let signers = block
        .signers(&certificates, Pkcs7Flags::empty())
        .map_err(|_| Error::Metadata)?;
    if signers.is_empty() {
        return Err(Error::Metadata);
    }
    for signer in &signers {
        if !permitted_key(signer)? {
            return Ok(None);
        }
    }
    let trust = X509StoreBuilder::new()
        .map_err(|_| Error::Metadata)?
        .build();
    let mut verified = Vec::new();
    block
        .verify(
            &certificates,
            &trust,
            Some(data),
            Some(&mut verified),
            Pkcs7Flags::BINARY | Pkcs7Flags::NOVERIFY,
        )
        .map_err(|_| Error::Metadata)?;
    if verified != data {
        return Err(Error::Metadata);
    }
    Ok(Some(
        signers
            .iter()
            .map(|signer| chain(signer, signed.certificates()))
            .collect(),
    ))
}

fn permitted_key(signer: &openssl::x509::X509Ref) -> Result<bool, Error> {
    use openssl::pkey::Id;
    let key = signer.public_key().map_err(|_| Error::Metadata)?;
    let minimum = match key.id() {
        Id::RSA | Id::RSA_PSS | Id::DSA => 1024,
        Id::EC => 224,
        _ => 0,
    };
    Ok(key.bits() >= minimum)
}

fn chain(
    signer: &openssl::x509::X509Ref,
    certificates: Option<&openssl::stack::StackRef<X509>>,
) -> Vec<X509> {
    let mut chain = vec![signer.to_owned()];
    if let Some(certificates) = certificates {
        while let Some(current) = chain.last() {
            let issuer = current.issuer_name();
            if issuer
                .try_cmp(current.subject_name())
                .is_ok_and(|order| order.is_eq())
            {
                break;
            }
            let parent = certificates.iter().find(|cert| {
                !chain.iter().any(|present| present.as_ref() == *cert)
                    && issuer
                        .try_cmp(cert.subject_name())
                        .is_ok_and(|order| order.is_eq())
                    && cert
                        .public_key()
                        .is_ok_and(|key| current.verify(&key).unwrap_or(false))
            });
            match parent {
                Some(cert) => chain.push(cert.to_owned()),
                None => break,
            }
        }
    }
    chain
}

fn supported_signer_digests(block: &openssl::pkcs7::Pkcs7Ref, release: u16) -> Result<bool, Error> {
    use foreign_types::ForeignTypeRef;
    use openssl_sys as ffi;
    use std::ptr::{null, null_mut};

    // SAFETY: OpenSSL's signer infos and their algorithm identifiers borrow
    // the live PKCS#7 object throughout this query.
    unsafe {
        let infos = ffi::PKCS7_get_signer_info(block.as_ptr()).cast::<ffi::OPENSSL_STACK>();
        if infos.is_null() {
            return Err(Error::Metadata);
        }
        let count = ffi::OPENSSL_sk_num(infos);
        if count <= 0 {
            return Err(Error::Metadata);
        }
        for index in 0..count {
            let info = ffi::OPENSSL_sk_value(infos, index);
            if info.is_null() {
                return Err(Error::Metadata);
            }
            let mut digest = null_mut();
            ffi::PKCS7_SIGNER_INFO_get0_algs(info.cast(), null_mut(), &mut digest, null_mut());
            if digest.is_null() {
                return Err(Error::Metadata);
            }
            let mut oid = null();
            ffi::X509_ALGOR_get0(&mut oid, null_mut(), null_mut(), digest);
            if oid.is_null() {
                return Err(Error::Metadata);
            }
            let supported = match ffi::OBJ_obj2nid(oid) {
                ffi::NID_sha224 | ffi::NID_sha256 | ffi::NID_sha384 | ffi::NID_sha512 => true,
                ffi::NID_sha3_224 | ffi::NID_sha3_256 | ffi::NID_sha3_384 | ffi::NID_sha3_512 => {
                    release >= 17
                }
                // MD2 and MD5 are disabled by the default JAR security policy.
                // A SHA-1 signature without a verified pre-2019 timestamp is disabled too.
                _ => false,
            };
            if !supported {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
