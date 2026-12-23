//! Java 8 and 11 CookieManager path order. Different names compare equal
//! even when they separate two unequal paths with the same name. This is
//! not a total order, so comparison direction, run boundaries and even the
//! search probes used by OpenJDK's TimSort affect the observable header.

use super::Cookie;
use std::cmp::Ordering::{self, Equal, Greater, Less};

fn compare(a: &Cookie, b: &Cookie) -> Ordering {
    if std::ptr::eq(a, b) || a.name != b.name {
        return Equal;
    }
    // Selection already established that both paths prefix the same URI.
    if a.path.as_deref().unwrap_or_default().len() >= b.path.as_deref().unwrap_or_default().len() {
        Less
    } else {
        Greater
    }
}

const MIN_MERGE: usize = 32;
const GALLOP: usize = 7;

/// Return false when a gallop exhausts the run expected to contain the
/// final element. CookieManager propagates Java's comparator contract error.
pub(super) fn sort(items: &mut [&Cookie]) -> bool {
    let mut min = items.len();
    let mut round = 0;
    while min >= MIN_MERGE {
        round |= min & 1;
        min >>= 1;
    }
    let mut runs = Vec::new();
    let mut scratch = Vec::new();
    let mut threshold = GALLOP;
    let mut start = 0;
    while start < items.len() {
        let count = extend_run(&mut items[start..], min + round);
        runs.push((start, count));
        start += count;
        while runs.len() >= 2 {
            let i = runs.len() - 2;
            let len = |j: usize| runs[j].1;
            let collapse = i > 0 && len(i - 1) <= len(i) + len(i + 1)
                || i > 1 && len(i - 2) <= len(i - 1) + len(i);
            let force = start == items.len();
            if !force && !collapse && len(i) > len(i + 1) {
                break;
            }
            let pair = if (force || collapse) && i > 0 && len(i - 1) < len(i + 1) {
                i - 1
            } else {
                i
            };
            let (base, left) = runs[pair];
            let (_, right) = runs.remove(pair + 1);
            runs[pair].1 += right;
            if !merge(
                &mut items[base..base + left + right],
                left,
                &mut scratch,
                &mut threshold,
            ) {
                return false;
            }
        }
    }
    true
}

fn extend_run(items: &mut [&Cookie], min: usize) -> usize {
    if items.len() < 2 {
        return items.len();
    }
    let descending = compare(items[1], items[0]) == Less;
    let mut run = 2;
    while run < items.len() && (compare(items[run], items[run - 1]) == Less) == descending {
        run += 1;
    }
    if descending {
        items[..run].reverse();
    }
    while run < min.min(items.len()) {
        let mut lo = 0;
        let mut hi = run;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if compare(items[run], items[mid]) == Less {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        items[lo..=run].rotate_right(1);
        run += 1;
    }
    run
}

// Search from the active end at distances 0, 1, 3, 7, ... and bisect the
// resulting interval in ascending index order, also for a backward merge.
fn boundary(items: &[&Cookie], back: bool, prefix: impl Fn(&Cookie) -> bool) -> usize {
    let (mut lo, mut hi) = (0, items.len());
    let mut offset = 0;
    while offset < items.len() {
        let i = if back {
            items.len() - 1 - offset
        } else {
            offset
        };
        let included = prefix(items[i]);
        if included {
            lo = i + 1;
        } else {
            hi = i;
        }
        if included == back {
            break;
        }
        offset = offset * 2 + 1;
    }
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if prefix(items[mid]) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

fn merge<'a>(
    items: &mut [&'a Cookie],
    mid: usize,
    scratch: &mut Vec<&'a Cookie>,
    threshold: &mut usize,
) -> bool {
    let start = boundary(&items[..mid], false, |x| compare(items[mid], x) != Less);
    if start == mid {
        return true;
    }
    let end = mid
        + boundary(&items[mid..], true, |x| {
            compare(items[mid - 1], x) == Greater
        });
    if end == mid {
        return true;
    }
    scratch.clear();
    scratch.extend_from_slice(&items[start..end]);
    let (left, right) = scratch.split_at(mid - start);
    let mut runs = [left, right];
    let back = left.len() > right.len();
    let mut out = &mut items[start..end];
    let mut take = |side: usize, count: usize, runs: &mut [&[&'a Cookie]; 2]| {
        let run = &mut runs[side];
        if back {
            let split = out.len() - count;
            let (rest, target) = std::mem::take(&mut out).split_at_mut(split);
            let (remaining, source) = run.split_at(run.len() - count);
            target.copy_from_slice(source);
            out = rest;
            *run = remaining;
        } else {
            let (target, rest) = std::mem::take(&mut out).split_at_mut(count);
            let (source, remaining) = run.split_at(count);
            target.copy_from_slice(source);
            out = rest;
            *run = remaining;
        }
    };
    let last = usize::from(back);
    let other = 1 - last;
    let done = |runs: &[&[&Cookie]; 2]| runs[last].len() <= 1 || runs[other].is_empty();
    let front = |run: &[&'a Cookie]| if back { run[run.len() - 1] } else { run[0] };
    take(other, 1, &mut runs);
    let mut limit = *threshold as isize;
    'merge: while !done(&runs) {
        let mut streak = [0isize; 2];
        loop {
            let wins = compare(front(runs[1]), front(runs[0])) == Less;
            let side = usize::from(wins != back);
            take(side, 1, &mut runs);
            if done(&runs) {
                break 'merge;
            }
            streak[1 - side] = 0;
            streak[side] += 1;
            if streak[side] >= limit {
                break;
            }
        }
        loop {
            let mut longest = 0;
            for side in [0, 1] {
                let key = front(runs[1 - side]);
                let cut = boundary(runs[side], back, |x| {
                    if side == 0 {
                        compare(key, x) != Less
                    } else {
                        compare(key, x) == Greater
                    }
                });
                let count = if back { runs[side].len() - cut } else { cut };
                longest = longest.max(count);
                take(side, count, &mut runs);
                if done(&runs) {
                    break 'merge;
                }
                take(1 - side, 1, &mut runs);
                if done(&runs) {
                    break 'merge;
                }
            }
            limit -= 1;
            if longest < GALLOP {
                limit = limit.max(0) + 2;
                break;
            }
        }
    }
    *threshold = limit.max(1) as usize;
    if runs[last].is_empty() {
        return false;
    }
    take(other, runs[other].len(), &mut runs);
    take(last, runs[last].len(), &mut runs);
    true
}
