//! Mounted domain keystores composed of native PKCS#12 stores.

mod configuration;

use super::*;
use crate::runtime_cli::archive::{Runtime, command_line, filesystem, http::char_array};
use std::borrow::Cow;

type Entries = BTreeMap<String, Entry>;

pub(super) struct Domain {
    separator: String,
    stores: BTreeMap<String, Entries>,
    initialized: bool,
    streams: usize,
}

impl Default for Domain {
    fn default() -> Self {
        Self {
            separator: " ".into(),
            stores: BTreeMap::new(),
            initialized: false,
            streams: 0,
        }
    }
}

impl KeyStore {
    pub(super) fn initialize(&mut self, entries: Entries) {
        if let Some(domain) = self.domain.as_mut() {
            domain.streams += 1;
            domain
                .stores
                .insert(format!("iostream{}", domain.streams), entries);
            domain.initialized = true;
        } else {
            self.entries = Some(entries);
        }
    }

    pub(super) fn size(&self) -> Option<usize> {
        if let Some(domain) = self.domain.as_ref() {
            return domain
                .initialized
                .then(|| domain.stores.values().map(BTreeMap::len).sum());
        }
        self.entries.as_ref().map(BTreeMap::len)
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (Cow<'_, str>, &Entry)> {
        let single = self
            .entries
            .iter()
            .flat_map(BTreeMap::iter)
            .map(|(name, entry)| (Cow::Borrowed(name.as_str()), entry));
        let domains = self.domain.iter().flat_map(|domain| {
            domain.stores.iter().flat_map(move |(member, entries)| {
                entries.iter().map(move |(alias, entry)| {
                    (
                        Cow::Owned(format!("{member}{}{alias}", domain.separator)),
                        entry,
                    )
                })
            })
        });
        single.chain(domains)
    }

    pub(super) fn lookup(&self, name: &str, accepts: impl Fn(&Entry) -> bool) -> Option<&Entry> {
        if let Some(domain) = self.domain.as_ref() {
            if let Some((member, alias)) = name.split_once(&domain.separator) {
                return domain
                    .stores
                    .get(member)?
                    .get(&alias.to_lowercase())
                    .filter(|entry| accepts(entry));
            }
            let alias = name.to_lowercase();
            return domain
                .stores
                .values()
                .filter_map(|store| store.get(&alias))
                .find(|entry| accepts(entry));
        }
        self.entries
            .as_ref()?
            .get(Self::alias(name, self.case_exact).as_ref())
            .filter(|entry| accepts(entry))
    }

    pub(super) fn writable(&mut self, name: &str) -> Option<(&mut Entries, String)> {
        if let Some(domain) = self.domain.as_mut() {
            let (member, alias) = name.split_once(&domain.separator)?;
            return Some((domain.stores.get_mut(member)?, alias.to_lowercase()));
        }
        let alias = Self::alias(name, self.case_exact).into_owned();
        Some((self.entries.as_mut()?, alias))
    }

    fn alias(name: &str, case_exact: bool) -> Cow<'_, str> {
        if case_exact {
            Cow::Borrowed(name)
        } else {
            Cow::Owned(name.to_lowercase())
        }
    }

    pub(super) fn unqualify_alias<'a>(&self, alias: &'a str) -> Option<&'a str> {
        let domain = self.domain.as_ref()?;
        alias.split_once(&domain.separator).map(|(_, name)| name)
    }

    pub(super) fn entry_attributes(&self, alias: &str) -> Vec<Vec<u8>> {
        if self.domain.is_some() {
            return Vec::new();
        }
        self.lookup(alias, |_| true)
            .and_then(|entry| entry.bag.as_ref())
            .map_or_else(Vec::new, pkcs12::Metadata::visible)
    }
}

struct Member {
    name: String,
    path: Option<String>,
    password_variable: Option<String>,
}

struct Plan {
    members: Vec<Member>,
    separator: Option<String>,
    loaded: Mutex<BTreeMap<String, Entries>>,
}

impl Plan {
    fn open(
        runtime: &Runtime,
        uri: &str,
        default_type: &str,
        release: i32,
    ) -> std::result::Result<Self, String> {
        let display = || format!("Error locating domain configuration data for: {uri}");
        let uri = url::Url::parse(uri).map_err(|_| display())?;
        let path = file_path(&uri).ok_or_else(display)?;
        let fragment = uri.fragment().map(decode_fragment);
        let contents =
            filesystem::read_bytes(runtime, &path.encode_utf16().collect::<Vec<_>>(), release)
                .map_err(|error| format!("{path}: {error}"))?;
        let text = String::from_utf8_lossy(&contents);
        let configuration = configuration::parse(&text, fragment.as_deref(), |name| match runtime
            .property_overrides
            .get(&name.encode_utf16().collect::<Vec<_>>())
        {
            Some(value) => value.as_ref().map(|value| String::from_utf16_lossy(value)),
            None => runtime.properties.get(name).cloned(),
        })?
        .filter(|configuration| !configuration.stores.is_empty())
        .ok_or_else(display)?;
        let mut members = Vec::with_capacity(configuration.stores.len());
        for (name, properties) in configuration.stores {
            let kind = properties
                .get("keystoretype")
                .map_or(default_type, String::as_str);
            let provider = properties.get("keystoreprovidername").map(String::as_str);
            if let Some(name) = provider.filter(|name| !matches!(*name, "SUN" | "SunJSSE")) {
                return Err(format!("Error locating JCE provider: {name}"));
            }
            if kind.to_uppercase() != "PKCS12" || (release == 8 && provider == Some("SUN")) {
                return Err(format!("java.security.KeyStoreException: {kind} not found"));
            }
            let path = properties
                .get("keystoreuri")
                .map(|location| {
                    if location.starts_with("file://") {
                        url::Url::parse(location)
                            .ok()
                            .as_ref()
                            .and_then(file_path)
                            .ok_or_else(|| {
                                format!(
                                    "Error processing keystore property: keystoreURI=\"{location}\""
                                )
                            })
                    } else {
                        Ok(location.clone())
                    }
                })
                .transpose()?;
            members.push(Member {
                name,
                path,
                password_variable: properties.get("keystorepasswordenv").cloned(),
            });
        }
        Ok(Self {
            members,
            separator: configuration.separator,
            loaded: Mutex::default(),
        })
    }

    fn load(
        &self,
        runtime: &Runtime,
        index: usize,
        release: i32,
        supplied: bool,
        password: Option<&str>,
    ) -> std::result::Result<(), String> {
        let member = &self.members[index];
        let password =
            if !supplied && let Some(variable) = &member.password_variable {
                Some(runtime.environment.get(variable).map(String::as_str).ok_or_else(|| {
                format!("Error processing keystore property: keystorePasswordEnv=\"{variable}\"")
            })?)
            } else {
                password
            };
        let entries = if let Some(path) = &member.path {
            let bytes = Zeroizing::new(
                filesystem::read_bytes(runtime, &path.encode_utf16().collect::<Vec<_>>(), release)
                    .map_err(|error| format!("{path}: {error}"))?,
            );
            pkcs12::entries(&bytes, password).map_err(|_| {
                "java.security.KeyStoreException: KeyStore instantiation failed".to_string()
            })?
        } else {
            BTreeMap::new()
        };
        self.loaded
            .lock()
            .expect("domain keystore plan")
            .insert(member.name.clone(), entries);
        Ok(())
    }
}

fn file_path(uri: &url::Url) -> Option<String> {
    if uri.host_str().is_some() || uri.query().is_some() {
        return None;
    }
    uri.to_file_path().ok()?.into_os_string().into_string().ok()
}

fn decode_fragment(fragment: &str) -> String {
    let mut bytes = fragment.as_bytes().iter().copied();
    let mut decoded = Vec::new();
    while let Some(next) = bytes.next() {
        if next == b'%' {
            let tail = bytes.clone();
            if let (Some(a), Some(b)) = (bytes.next(), bytes.next())
                && let (Some(a), Some(b)) = ((a as char).to_digit(16), (b as char).to_digit(16))
            {
                decoded.push((a * 16 + b) as u8);
                continue;
            }
            bytes = tail;
        }
        decoded.push(next);
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub(super) fn link<T: 'static>(
    linker: &mut Linker<T>,
    runtime: fn(&mut T) -> &mut Runtime,
) -> Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreDomainOpen.name(),
        |mut caller: Caller<'_, T>| {
            let store = KeyStore {
                domain: Some(Domain::default()),
                ..KeyStore::default()
            };
            ExternRef::new(&mut caller, Arc::new(Mutex::new(store)))
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreDomainPlan.name(),
        move |mut caller: Caller<'_, T>,
              uri: GuestArray,
              default_type: GuestArray,
              release: i32,
              template: GuestArray,
              names: GuestArray,
              text: Rooted<StructRef>| {
            let uri = string(&mut caller, &uri)?;
            let default_type = string(&mut caller, &default_type)?;
            match Plan::open(runtime(caller.data_mut()), &uri, &default_type, release) {
                Ok(plan) => {
                    let aliases = plan
                        .members
                        .iter()
                        .map(|member| member.name.encode_utf16().collect())
                        .collect();
                    let names = command_line::strings(&mut caller, template, names, text, aliases)?;
                    let plan = ExternRef::new(&mut caller, Arc::new(plan))?;
                    Ok((Some(plan), Some(names), None))
                }
                Err(error) => Ok((
                    None,
                    None,
                    Some(char_array(&mut caller, &template, error.encode_utf16())?),
                )),
            }
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreDomainMember.name(),
        move |mut caller: Caller<'_, T>,
              plan: Handle,
              index: i32,
              release: i32,
              supplied: i32,
              chars: Option<GuestArray>,
              template: GuestArray| {
            let password = password(&mut caller, chars)?;
            let plan = object::<Arc<Plan>, _>(&caller, &plan)?.clone();
            plan.members
                .get(index as usize)
                .context("domain keystore index out of range")?;
            let result = plan.load(
                runtime(caller.data_mut()),
                index as usize,
                release,
                supplied != 0,
                password.as_deref().map(String::as_str),
            );
            result
                .err()
                .map(|error| char_array(&mut caller, &template, error.encode_utf16()))
                .transpose()
        },
    )?;
    linker.func_wrap(
        abi::MODULE,
        Import::KeyStoreDomainFinish.name(),
        |caller: Caller<'_, T>, store: Handle, plan: Handle| {
            let plan = object::<Arc<Plan>, _>(&caller, &plan)?;
            let store = state::<KeyStore, _>(&caller, &store)?;
            let mut store = store.lock().expect("domain keystore");
            let domain = store.domain.as_mut().context("domain keystore required")?;
            if let Some(separator) = &plan.separator {
                domain.separator.clone_from(separator);
            }
            domain
                .stores
                .append(&mut plan.loaded.lock().expect("domain keystore plan"));
            domain.initialized = true;
            Ok(())
        },
    )?;
    Ok(())
}
