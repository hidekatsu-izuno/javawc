use std::{
    io::Read,
    path::{Component, Path, PathBuf},
};

use rustix::fs::{Mode, OFlags, ResolveFlags, openat2};
use wasmtime_wasi::filesystem::Dir;

use super::Snapshot;

const CONTROLLERS: [&str; 5] = ["cpu", "cpuacct", "cpuset", "memory", "pids"];
const MAX_METADATA: u64 = 1024 * 1024;

pub(super) fn capture(mounts: &[(String, Dir)]) -> Snapshot {
    let read = |path: &Path| read_guest(mounts, path);
    let totals = read(Path::new("/proc/meminfo")).and_then(|text| {
        let memory = meminfo(&text, "MemTotal:")?;
        let swap = meminfo(&text, "SwapTotal:")?;
        (memory > 0).then_some((memory, swap))
    });
    let contained = totals.and_then(|(memory, _)| detect(read, memory as u64));
    Snapshot {
        totals,
        supported: contained.is_some(),
        containerized: contained.unwrap_or(false),
    }
}

fn detect(read: impl Fn(&Path) -> Option<String>, memory_total: u64) -> Option<bool> {
    let controllers = read(Path::new("/proc/cgroups"))?;
    let active = controllers
        .lines()
        .filter_map(|line| {
            let mut columns = line.split_ascii_whitespace();
            let name = columns.next()?;
            let hierarchy: u32 = columns.next()?.parse().ok()?;
            let enabled = columns.nth(1)? == "1";
            (enabled && CONTROLLERS.contains(&name)).then_some((name, hierarchy))
        })
        .collect::<Vec<_>>();
    if active.is_empty() {
        return None;
    }

    let entries = read(Path::new("/proc/self/cgroup"))?;
    let mounts = read(Path::new("/proc/self/mountinfo"))?;
    let mounts = mounts.lines().filter_map(Mount::parse).collect::<Vec<_>>();
    let allowed_cpus =
        read(Path::new("/proc/self/status")).and_then(|status| allowed_cpus(&status));
    if active.iter().all(|(_, hierarchy)| *hierarchy == 0) {
        let (mount, path) = controller_path(&entries, &mounts, None)?;
        let ancestors = || path.ancestors().take_while(|p| p.starts_with(&mount.point));
        let visible = read(&path.join("cgroup.controllers")).is_some()
            || read(&path.join("memory.max")).is_some()
            || read(&path.join("cpu.max")).is_some();
        return visible.then(|| {
            mount.read_only
                || ancestors().any(|path| {
                    memory_limited(read(&path.join("memory.max")), memory_total)
                        || read(&path.join("cpu.max")).is_some_and(|limit| {
                            let mut values = limit.split_ascii_whitespace();
                            cpu_limited(values.next(), values.next(), allowed_cpus)
                        })
                })
        });
    }

    let mut all_read_only = true;
    let mut limited = false;
    for (controller, hierarchy) in active {
        if hierarchy == 0 {
            continue;
        }
        let (mount, path) = controller_path(&entries, &mounts, Some(controller))?;
        let file = match controller {
            "cpu" => "cpu.cfs_period_us",
            "cpuacct" => "cpuacct.usage",
            "cpuset" => "cpuset.cpus",
            "memory" => "memory.limit_in_bytes",
            "pids" => "pids.max",
            _ => unreachable!(),
        };
        read(&path.join(file))?;
        all_read_only &= mount.read_only;
        for ancestor in path.ancestors().take_while(|p| p.starts_with(&mount.point)) {
            if controller == "memory" {
                limited |= memory_limited(read(&ancestor.join(file)), memory_total);
            } else if controller == "cpu" {
                limited |= cpu_limited(
                    read(&ancestor.join("cpu.cfs_quota_us"))
                        .as_deref()
                        .map(str::trim),
                    read(&ancestor.join(file)).as_deref().map(str::trim),
                    allowed_cpus,
                );
            }
        }
    }
    Some(all_read_only || limited)
}

struct Mount<'a> {
    root: PathBuf,
    point: PathBuf,
    kind: &'a str,
    controllers: &'a str,
    read_only: bool,
}

impl<'a> Mount<'a> {
    fn parse(line: &'a str) -> Option<Self> {
        let (before, after) = line.split_once(" - ")?;
        let mut fields = before.split_ascii_whitespace().skip(3);
        let root = mount_path(fields.next()?)?;
        let point = mount_path(fields.next()?)?;
        let read_only = fields.next()?.split(',').any(|option| option == "ro");
        let mut info = after.split_ascii_whitespace();
        let kind = info.next()?;
        let controllers = info.nth(1)?;
        matches!(kind, "cgroup" | "cgroup2").then_some(Self {
            root,
            point,
            kind,
            controllers,
            read_only,
        })
    }
}

fn controller_path<'a>(
    entries: &str,
    mounts: &'a [Mount<'_>],
    controller: Option<&str>,
) -> Option<(&'a Mount<'a>, PathBuf)> {
    let path = entries.lines().find_map(|line| {
        let mut fields = line.splitn(3, ':');
        let id = fields.next()?;
        let names = fields.next()?;
        let path = Path::new(fields.next()?);
        let matches = match controller {
            None => id == "0" && names.is_empty(),
            Some(name) => names.split(',').any(|entry| entry == name),
        };
        (matches && safe_absolute(path)).then_some(path)
    })?;
    mounts
        .iter()
        .filter_map(|mount| {
            let matches = match controller {
                None => mount.kind == "cgroup2",
                Some(name) => {
                    mount.kind == "cgroup"
                        && mount.controllers.split(',').any(|entry| entry == name)
                }
            };
            if !matches {
                return None;
            }
            // A cgroup namespace can report '/' for the root of its delegated mount.
            let relative = if path == Path::new("/") {
                Path::new("")
            } else {
                path.strip_prefix(&mount.root).ok()?
            };
            Some((mount, mount.point.join(relative)))
        })
        .max_by_key(|(mount, _)| mount.root.components().count())
}

// Share only the path parser with the host scheduler. Guest queries still
// resolve and read their own metadata exclusively through read_guest.
pub(in crate::runtime_cli) fn unified_paths(entries: &str, mounts: &str) -> Option<Vec<PathBuf>> {
    let mounts = mounts.lines().filter_map(Mount::parse).collect::<Vec<_>>();
    let (mount, path) = controller_path(entries, &mounts, None)?;
    Some(
        path.ancestors()
            .take_while(|p| p.starts_with(&mount.point))
            .map(Path::to_owned)
            .collect(),
    )
}

fn mount_path(field: &str) -> Option<PathBuf> {
    let path = PathBuf::from(
        field
            .replace(r"\040", " ")
            .replace(r"\011", "\t")
            .replace(r"\012", "\n")
            .replace(r"\134", "\\"),
    );
    safe_absolute(&path).then_some(path)
}

fn safe_absolute(path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
}

fn meminfo(text: &str, label: &str) -> Option<i64> {
    let mut values = text
        .lines()
        .find_map(|line| line.strip_prefix(label))?
        .split_ascii_whitespace();
    let amount: i64 = values.next()?.parse().ok()?;
    (amount >= 0 && values.next()? == "kB").then_some(())?;
    amount.checked_mul(1024)
}

fn allowed_cpus(status: &str) -> Option<u64> {
    let entries = status
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))?;
    entries.trim().split(',').try_fold(0u64, |count, entry| {
        let (first, last) = entry.split_once('-').unwrap_or((entry, entry));
        let first: u64 = first.parse().ok()?;
        let last: u64 = last.parse().ok()?;
        count.checked_add(last.checked_sub(first)?.checked_add(1)?)
    })
}

fn memory_limited(limit: Option<String>, total: u64) -> bool {
    limit
        .and_then(|text| text.trim().parse::<u64>().ok())
        .is_some_and(|limit| limit < total)
}

fn cpu_limited(quota: Option<&str>, period: Option<&str>, allowed: Option<u64>) -> bool {
    let parse = |value: Option<&str>| value.and_then(|entry| entry.parse::<u64>().ok());
    match (parse(quota), parse(period), allowed) {
        (Some(quota), Some(period), Some(allowed)) if quota > 0 && period > 0 => {
            quota.div_ceil(period) < allowed
        }
        (Some(quota), Some(period), None) => quota > 0 && period > 0,
        _ => false,
    }
}

fn read_guest(mounts: &[(String, Dir)], path: &Path) -> Option<String> {
    let (dir, relative, _) = mounts
        .iter()
        .rev()
        .filter_map(|(name, dir)| {
            let prefix = Path::new(name);
            if !prefix.is_absolute() {
                return None;
            }
            let relative = path.strip_prefix(prefix).ok()?;
            Some((dir, relative, prefix.components().count()))
        })
        .max_by_key(|(_, _, depth)| *depth)?;
    let file = std::fs::File::from(
        openat2(
            &*dir.dir,
            relative,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK,
            Mode::empty(),
            ResolveFlags::BENEATH | ResolveFlags::NO_MAGICLINKS,
        )
        .ok()?,
    );
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(MAX_METADATA + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= MAX_METADATA).then_some(text)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn recognizes_read_only_v1_mounts_and_finite_memory_limits() {
        let mut files = HashMap::from([
            ("/proc/cgroups", "cpu 2 2 1\ncpuacct 2 2 1\nmemory 4 2 1\n"),
            (
                "/proc/self/cgroup",
                "2:cpu,cpuacct:/test/worker\n4:memory:/test/worker\n",
            ),
            (
                "/proc/self/mountinfo",
                concat!(
                    "41 22 0:38 /test /sys/fs/cgroup/cpu ro - cgroup none rw,cpu,cpuacct\n",
                    "42 22 0:39 /test /sys/fs/cgroup/memory ro - cgroup none rw,memory\n",
                ),
            ),
            ("/sys/fs/cgroup/cpu/worker/cpu.cfs_period_us", "100000\n"),
            ("/sys/fs/cgroup/cpu/worker/cpu.cfs_quota_us", "-1\n"),
            ("/sys/fs/cgroup/cpu/worker/cpuacct.usage", "42\n"),
            (
                "/sys/fs/cgroup/memory/worker/memory.limit_in_bytes",
                "9223372036854771712\n",
            ),
        ]);
        let snapshot = |files: &HashMap<&str, &str>| {
            detect(
                |path| files.get(path.to_str()?).map(|text| (*text).to_owned()),
                4096,
            )
        };
        assert_eq!(snapshot(&files), Some(true));
        files.insert(
            "/proc/self/mountinfo",
            concat!(
                "41 22 0:38 /test /sys/fs/cgroup/cpu rw - cgroup none rw,cpu,cpuacct\n",
                "42 22 0:39 /test /sys/fs/cgroup/memory rw - cgroup none rw,memory\n",
            ),
        );
        assert_eq!(snapshot(&files), Some(false));
        files.insert("/sys/fs/cgroup/memory/memory.limit_in_bytes", "2048\n");
        assert_eq!(snapshot(&files), Some(true));
        files.remove("/sys/fs/cgroup/cpu/worker/cpuacct.usage");
        assert_eq!(snapshot(&files), None);
    }
}
