//! Java indexes a cookie by both its domain and the URI used at insertion.
//! The indexes are pruned lazily on matching reads. A cookie's mutable key
//! (name, domain and path) must be re-read when testing jar membership.
use super::*;
use crate::runtime_cli::archive::uri::cookie_uri_value;
use std::collections::{HashMap, HashSet, VecDeque};

type Handle = Arc<OwnedRooted<StructRef>>;

#[derive(Default)]
pub(super) struct Jar {
    pub members: Vec<Handle>,
    domains: Index,
    origins: Index,
}

#[derive(Default)]
struct Index {
    buckets: Vec<Bucket>,
    capacity: usize,
}
struct Bucket {
    name: String,
    hash: usize,
    uri: Option<OwnedRooted<StructRef>>,
    cookies: Vec<Handle>,
}

fn remove_one<T>(caller: &mut Caller<'_, T>, items: &mut Vec<Handle>, key: &Key) -> Result<bool> {
    for (i, h) in items.iter().enumerate() {
        let object = h.to_rooted(&mut *caller);
        if &Key::read(caller, &object)? == key {
            items.remove(i);
            return Ok(true);
        }
    }
    Ok(false)
}

impl Index {
    fn add<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        name: String,
        is_uri: bool,
        key: &Key,
        handle: Handle,
    ) -> Result<()> {
        let hash = if is_uri {
            cookie_uri_value(&name, None)?
        } else {
            name.encode_utf16().fold(0i32, |hash, u| {
                hash.wrapping_mul(31).wrapping_add(i32::from(u))
            })
        } as u32;
        let hash = (hash ^ (hash >> 16)) as usize;
        for bucket in &mut self.buckets {
            if bucket.hash == hash
                && if is_uri {
                    cookie_uri_value(&name, Some(&bucket.name))? != 0
                } else {
                    name == bucket.name
                }
            {
                remove_one(caller, &mut bucket.cookies, key)?;
                bucket.cookies.push(handle);
                return Ok(());
            }
        }
        // Match HashMap traversal for the Java lists built from the two indexes.
        self.buckets.push(Bucket {
            name,
            hash,
            uri: None,
            cookies: vec![handle],
        });
        if self.buckets.len() > self.capacity * 3 / 4 {
            self.capacity = (self.capacity * 2).max(16);
        }
        self.buckets.sort_by_key(|b| b.hash & (self.capacity - 1));
        Ok(())
    }
}

#[derive(Hash, PartialEq, Eq)]
struct Key(String, Option<String>, Option<String>);
impl Key {
    // Values and comments can be large. Membership uses only these three strings.
    fn read<T>(caller: &mut Caller<'_, T>, object: &Object) -> Result<Self> {
        let mut text = |field| {
            let string = string_field(caller, object, field)?;
            read_string(caller, string)
        };
        let mut name = text(NAME)?.context("missing cookie name")?;
        name.make_ascii_lowercase();
        Ok(Self(name, text(DOMAIN)?, text(PATH)?))
    }
}

fn is_expired<T>(caller: &mut Caller<'_, T>, object: &Object) -> Result<bool> {
    let max_age = object
        .payload_field(&mut *caller, MAX_AGE as usize)?
        .unwrap_i64();
    let created = object
        .payload_field(&mut *caller, CREATED as usize)?
        .unwrap_i64();
    Ok(cookie_value::expired(max_age, created))
}

impl Jar {
    pub fn change<T>(
        &mut self,
        caller: &mut Caller<'_, T>,
        object: Object,
        origin: Option<String>,
        add: bool,
    ) -> Result<bool> {
        let key = Key::read(caller, &object)?;
        let removed = remove_one(caller, &mut self.members, &key)?;
        if !add
            || object
                .payload_field(&mut *caller, MAX_AGE as usize)?
                .unwrap_i64()
                == 0
        {
            return Ok(removed);
        }
        let handle = Arc::new(object.to_owned_rooted(&mut *caller)?);
        self.members.push(handle.clone());
        if let Some(domain) = key.1.clone() {
            self.domains
                .add(caller, domain, false, &key, handle.clone())?;
        }
        if let Some(origin) = origin {
            self.origins.add(caller, origin, true, &key, handle)?;
        }
        Ok(true)
    }

    pub fn uris<T>(&mut self, caller: &mut Caller<'_, T>, template: &Object) -> Result<Vec<Val>> {
        let text =
            string_field(caller, template, 0)?.context("missing cookie URI string template")?;
        let chars = array_field(&mut *caller, &text, 0)?;
        self.origins.buckets.retain(|b| !b.cookies.is_empty());
        let mut values = Vec::new();
        for bucket in &mut self.origins.buckets {
            if bucket.uri.is_none() {
                let name = new_string(caller, &text, &chars, &bucket.name)?;
                let uri = struct_like(caller, template, &[structure(name), Val::AnyRef(None)])?;
                bucket.uri = Some(uri.to_owned_rooted(&mut *caller)?);
            }
            values.push(structure(
                bucket.uri.as_ref().unwrap().to_rooted(&mut *caller),
            ));
        }
        Ok(values)
    }

    pub fn all<T>(&mut self, caller: &mut Caller<'_, T>, purge: bool) -> Result<Vec<Val>> {
        let mut values = Vec::new();
        let mut expired = Vec::new();
        for (index, h) in self.members.iter().enumerate() {
            let object = h.to_rooted(&mut *caller);
            if purge && is_expired(caller, &object)? {
                expired.push(index);
            } else {
                values.push(structure(object));
            }
        }
        for index in expired.into_iter().rev() {
            self.members.remove(index);
        }
        Ok(values)
    }

    pub fn get<T>(&mut self, caller: &mut Caller<'_, T>, target: &Target<'_>) -> Result<Vec<Val>> {
        let mut active: HashMap<Key, VecDeque<usize>> = HashMap::new();
        for (index, h) in self.members.iter().enumerate() {
            let object = h.to_rooted(&mut *caller);
            active
                .entry(Key::read(caller, &object)?)
                .or_default()
                .push_back(index);
        }
        let mut seen = HashSet::new();
        let mut expired = Vec::new();
        let mut values = Vec::new();
        for (is_uri, index) in [(false, &mut self.domains), (true, &mut self.origins)] {
            for bucket in &mut index.buckets {
                if is_uri && cookie_uri_value(&target.origin, Some(&bucket.name))? == 0 {
                    continue;
                }
                let mut stale = Vec::new();
                for (i, h) in bucket.cookies.iter().enumerate() {
                    let object = h.to_rooted(&mut *caller);
                    let version = object
                        .payload_field(&mut *caller, VERSION as usize)?
                        .unwrap_i32();
                    if !is_uri
                        && !cookie_value::domain_matches(
                            Some(&bucket.name),
                            target.host,
                            version == 0,
                        )
                    {
                        continue;
                    }
                    let key = Key::read(caller, &object)?;
                    let Some(matches) = active.get_mut(&key).filter(|entries| !entries.is_empty())
                    else {
                        stale.push(i);
                        continue;
                    };
                    if is_expired(caller, &object)? {
                        stale.push(i);
                        expired.push(matches.pop_front().unwrap());
                    } else if (target.secure()
                        || object
                            .payload_field(&mut *caller, FLAGS as usize)?
                            .unwrap_i32()
                            & SECURE
                            == 0)
                        && seen.insert(key)
                    {
                        values.push(structure(object));
                    }
                }
                for i in stale.into_iter().rev() {
                    bucket.cookies.remove(i);
                }
            }
        }
        expired.sort_unstable();
        for i in expired.into_iter().rev() {
            self.members.remove(i);
        }
        Ok(values)
    }
}
