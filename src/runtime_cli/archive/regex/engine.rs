//! Ordered backtracking with a reversible trail for captures and repetitions.

use std::{cell::OnceCell, collections::HashMap};

use javawc::{java::identifier::CharacterProperty as Query, wasm::archive_runtime::regex as abi};
use memchr::memmem::Finder;

use super::{
    super::{break_iterator::grapheme::Grapheme, string_case::CaseData},
    classes,
    parse::{self, Anchor, Assertion, Atom, Node},
    point_at,
};

pub(super) struct Program {
    pub ascii: Option<std::sync::Arc<super::ascii::Key>>,
    code: Code,
    minimum: usize,
    prefix: Option<Box<Finder<'static>>>,
    pub groups: usize,
    pub names: HashMap<String, usize>,
    pub flags: i32,
    release: i32,
    case: CaseData,
}

#[derive(Default)]
struct Code {
    ops: Vec<Op>,
    repetitions: usize,
}

enum Op {
    Rune(Atom),
    Fork(usize),
    Jump(usize),
    OpenGroup(usize),
    CloseGroup(usize),
    Enter(usize),
    Repeat {
        id: usize,
        min: usize,
        max: usize,
        end: usize,
        greedy: bool,
    },
    Increment(usize, usize),
    Assert(Assertion, Code),
    Accept,
}

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub from: usize,
    pub to: usize,
    pub anchoring: bool,
    pub transparent: bool,
    pub previous: usize,
    pub last: usize,
}

#[derive(Clone, Default)]
pub(super) struct EndState {
    pub hit: bool,
    pub required: bool,
}

impl Program {
    pub fn compile(source: &[u16], flags: i32, release: i32) -> Result<Self, parse::Error> {
        let parsed = parse::parse(source, flags, release)?;
        let case = CaseData::load(release).map_err(|_| parse::Error {
            message: "Unsupported Java release".to_owned(),
            index: -1,
        })?;
        let minimum = parsed.node.minimum_length();
        let code = Code::compile(parsed.node);
        let prefix = code.literal_prefix();
        Ok(Self {
            code,
            minimum,
            ascii: super::ascii::Key::new(source, flags, release),
            prefix,
            groups: parsed.groups,
            names: parsed.names,
            flags: parsed.flags,
            release,
            case,
        })
    }

    pub fn literal_unit(&self) -> Option<u16> {
        match self.code.ops.as_slice() {
            [
                Op::Rune(Atom::Rune(classes::Set::Range(start, end, flags))),
                Op::Accept,
            ] if start == end
                && flags & abi::CASE_INSENSITIVE == 0
                && !(0xd800..=0xdfff).contains(start) =>
            {
                u16::try_from(*start).ok()
            }
            _ => None,
        }
    }

    pub fn find(
        &self,
        text: &[u16],
        bounds: Bounds,
        at: usize,
        search: bool,
        require_end: bool,
        ends: &mut EndState,
    ) -> Option<Vec<i32>> {
        let anchored_end = require_end.then_some(bounds.to);
        let grapheme_end = OnceCell::new();
        let context = Context {
            grapheme_end: &grapheme_end,
            text,
            bounds,
            release: self.release,
            case: &self.case,
            anchor_from: if bounds.anchoring { bounds.from } else { 0 },
            anchor_to: if bounds.anchoring {
                bounds.to
            } else {
                text.len()
            },
        };
        let mut start = at;
        let initial = vec![-1; 2 * (self.groups + 1)];
        let prefix = self.prefix.as_deref().filter(|_| search);
        loop {
            if let Some(prefix) = prefix {
                let Some(offset) = find_prefix(prefix, &text[start..bounds.to]) else {
                    ends.hit = true;
                    return None;
                };
                start += offset;
            }
            // Pattern.Start stops before an impossible suffix. Running a
            // zero-width boundary there could incorrectly set requireEnd.
            if search && bounds.to.saturating_sub(start) < self.minimum {
                ends.hit = true;
                return None;
            }
            if let Some((end, mut groups)) =
                context.run(&self.code, start, anchored_end, &initial, ends)
            {
                groups[0] = start as i32;
                groups[1] = end as i32;
                return Some(groups);
            }
            if !search {
                return None;
            }
            if start >= bounds.to {
                ends.hit = true;
                return None;
            }
            start += point_at(&text[..bounds.to], start).1;
        }
    }
}

// Search native-endian UTF-16 bytes. A byte match spanning two adjacent
// units is not a candidate. Resume at the next aligned position, preserving
// overlapping occurrences even if an earlier occurrence failed its suffix.
fn find_prefix(prefix: &Finder<'_>, text: &[u16]) -> Option<usize> {
    // SAFETY: u16 has no padding or uninitialized bytes. The read-only view
    // has the same extent and lifetime as the slice and u8 needs no alignment.
    let bytes = unsafe {
        std::slice::from_raw_parts(text.as_ptr().cast::<u8>(), std::mem::size_of_val(text))
    };
    let mut pos = 0;
    loop {
        pos += prefix.find(&bytes[pos..])?;
        if pos % 2 == 0 {
            return Some(pos / 2);
        }
        pos += 1;
    }
}

impl Code {
    fn literal_prefix(&self) -> Option<Box<Finder<'static>>> {
        let mut bytes = Vec::new();
        // A shorter mandatory prefix remains sound for very long patterns.
        for op in self.ops.iter().take(128) {
            let Op::Rune(Atom::Rune(classes::Set::Range(start, end, flags))) = op else {
                break;
            };
            if start != end || *start > 0x7f || flags & abi::CASE_INSENSITIVE != 0 {
                break;
            }
            bytes.extend((*start as u16).to_ne_bytes());
        }
        (!bytes.is_empty()).then(|| Box::new(Finder::new(&bytes).into_owned()))
    }

    fn compile(node: Node) -> Self {
        let mut code = Self::default();
        code.emit(node);
        code.ops.push(Op::Accept);
        code
    }

    fn emit(&mut self, node: Node) {
        match node {
            Node::Atom(atom) => self.ops.push(Op::Rune(atom)),
            Node::Sequence(nodes) => {
                for node in nodes {
                    self.emit(node);
                }
            }
            Node::Choice(nodes) => {
                let mut choices = nodes.into_iter().peekable();
                let mut exits = Vec::new();
                while let Some(node) = choices.next() {
                    if choices.peek().is_none() {
                        self.emit(node);
                        break;
                    }
                    let alternative = self.ops.len();
                    self.ops.push(Op::Fork(0));
                    self.emit(node);
                    exits.push(self.ops.len());
                    self.ops.push(Op::Jump(0));
                    self.ops[alternative] = Op::Fork(self.ops.len());
                }
                for exit in exits {
                    self.ops[exit] = Op::Jump(self.ops.len());
                }
            }
            Node::Group(id, node) => {
                self.ops.push(Op::OpenGroup(id));
                self.emit(*node);
                self.ops.push(Op::CloseGroup(id));
            }
            Node::Repeat {
                node,
                min,
                max,
                greedy,
                ..
            } => {
                let id = self.repetitions;
                self.repetitions += 1;
                self.ops.push(Op::Enter(id));
                let head = self.ops.len();
                self.ops.push(Op::Repeat {
                    id,
                    min,
                    max,
                    end: 0,
                    greedy,
                });
                self.emit(*node);
                self.ops.push(Op::Increment(id, head));
                self.ops[head] = Op::Repeat {
                    id,
                    min,
                    max,
                    end: self.ops.len(),
                    greedy,
                };
            }
            Node::Assert(assertion, node) => {
                self.ops.push(Op::Assert(assertion, Self::compile(*node)));
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct RepeatState {
    count: usize,
    position: usize,
    stalled: bool,
}

enum Undo {
    Capture(usize, i32),
    GroupStart(usize, i32),
    Repeat(usize, RepeatState),
}

struct Frame {
    instruction: usize,
    position: usize,
    checkpoint: usize,
}

struct State {
    groups: Vec<i32>,
    starts: Vec<i32>,
    repeats: Vec<RepeatState>,
    trail: Vec<Undo>,
    choices: Vec<Frame>,
}

impl State {
    fn open_group(&mut self, group: usize, position: i32) {
        let previous = std::mem::replace(&mut self.starts[group], position);
        if !self.choices.is_empty() {
            self.trail.push(Undo::GroupStart(group, previous));
        }
    }

    fn save(&mut self, slot: usize, position: i32) {
        let previous = std::mem::replace(&mut self.groups[slot], position);
        if !self.choices.is_empty() {
            self.trail.push(Undo::Capture(slot, previous));
        }
    }

    fn repeat(&mut self, id: usize, value: RepeatState) {
        let previous = std::mem::replace(&mut self.repeats[id], value);
        if !self.choices.is_empty() {
            self.trail.push(Undo::Repeat(id, previous));
        }
    }

    fn fork(&mut self, instruction: usize, position: usize) {
        self.choices.push(Frame {
            instruction,
            position,
            checkpoint: self.trail.len(),
        });
    }

    fn backtrack(&mut self) -> Option<Frame> {
        let frame = self.choices.pop()?;
        while self.trail.len() > frame.checkpoint {
            match self.trail.pop().unwrap() {
                Undo::Capture(slot, value) => self.groups[slot] = value,
                Undo::GroupStart(group, value) => self.starts[group] = value,
                Undo::Repeat(id, value) => self.repeats[id] = value,
            }
        }
        Some(frame)
    }
}

#[derive(Clone, Copy)]
struct Context<'a> {
    grapheme_end: &'a OnceCell<usize>,
    text: &'a [u16],
    bounds: Bounds,
    release: i32,
    case: &'a CaseData,
    anchor_from: usize,
    anchor_to: usize,
}

impl Context<'_> {
    fn run(
        self,
        code: &Code,
        mut position: usize,
        required_end: Option<usize>,
        groups: &[i32],
        ends: &mut EndState,
    ) -> Option<(usize, Vec<i32>)> {
        let mut state = State {
            groups: groups.to_vec(),
            starts: vec![-1; groups.len() / 2],
            repeats: vec![RepeatState::default(); code.repetitions],
            trail: Vec::new(),
            choices: Vec::new(),
        };
        let mut pc = 0;
        loop {
            let advanced = match &code.ops[pc] {
                Op::Rune(Atom::Composed(set)) => {
                    if position >= self.bounds.to {
                        ends.hit = true;
                        false
                    } else {
                        let mut best = None;
                        super::canonical::class_ends(
                            set,
                            &self.text[..self.bounds.to],
                            position,
                            self.case,
                            |end| {
                                if let Some(previous) = best.replace(end) {
                                    state.fork(pc + 1, previous);
                                }
                            },
                        );
                        if let Some(end) = best {
                            position = end;
                            true
                        } else {
                            if self.release <= 17
                                && position + point_at(self.text, position).1 == self.bounds.to
                            {
                                ends.hit = true;
                            }
                            false
                        }
                    }
                }
                Op::Rune(atom) => {
                    if let Some(end) = self.rune(atom, position, &state.groups, ends) {
                        position = end;
                        true
                    } else {
                        false
                    }
                }
                Op::Fork(alternative) => {
                    state.fork(*alternative, position);
                    true
                }
                Op::Jump(target) => {
                    pc = *target;
                    continue;
                }
                Op::OpenGroup(group) => {
                    state.open_group(*group, position as i32);
                    true
                }
                Op::CloseGroup(group) => {
                    state.save(2 * group, state.starts[*group]);
                    state.save(2 * group + 1, position as i32);
                    true
                }
                Op::Enter(id) => {
                    state.repeat(
                        *id,
                        RepeatState {
                            position,
                            ..RepeatState::default()
                        },
                    );
                    true
                }
                Op::Repeat {
                    id,
                    min,
                    max,
                    end,
                    greedy,
                } => {
                    let repetition = state.repeats[*id];
                    if repetition.count >= *min {
                        if repetition.count == *max || repetition.stalled {
                            pc = *end;
                            continue;
                        }
                        if *greedy {
                            state.fork(*end, position);
                        } else {
                            state.fork(pc + 1, position);
                            pc = *end;
                            continue;
                        }
                    }
                    true
                }
                Op::Increment(id, target) => {
                    let previous = state.repeats[*id];
                    state.repeat(
                        *id,
                        RepeatState {
                            count: previous.count + 1,
                            position,
                            stalled: previous.position == position,
                        },
                    );
                    pc = *target;
                    continue;
                }
                Op::Assert(kind, inner) => {
                    self.assert(*kind, inner, &mut position, &mut state, ends)
                }
                Op::Accept if required_end.is_none_or(|end| end == position) => {
                    return Some((position, state.groups));
                }
                Op::Accept => false,
            };
            if advanced {
                pc += 1;
            } else {
                let retry = state.backtrack()?;
                pc = retry.instruction;
                position = retry.position;
            }
        }
    }

    fn assert(
        self,
        kind: Assertion,
        code: &Code,
        position: &mut usize,
        state: &mut State,
        ends: &mut EndState,
    ) -> bool {
        let mut look = self;
        if self.bounds.transparent && !matches!(kind, Assertion::Atomic) {
            look.bounds.from = 0;
            look.bounds.to = self.text.len();
        }
        let matched = match kind {
            Assertion::Ahead(_) => look.run(code, *position, None, &state.groups, ends),
            Assertion::Behind(_) => (look.bounds.from..=*position)
                .rev()
                .find_map(|start| look.run(code, start, Some(*position), &state.groups, ends)),
            Assertion::Atomic => self.run(code, *position, None, &state.groups, ends),
        };
        if matches!(kind, Assertion::Ahead(false) | Assertion::Behind(false)) {
            if matches!(kind, Assertion::Ahead(false)) && *position >= look.bounds.to {
                ends.required = true;
            }
            return matched.is_none();
        }
        let Some((end, groups)) = matched else {
            return false;
        };
        if matches!(kind, Assertion::Atomic) {
            *position = end;
        }
        for (slot, group) in groups.into_iter().enumerate() {
            if group != state.groups[slot] {
                state.save(slot, group);
            }
        }
        true
    }

    fn rune(
        self,
        atom: &Atom,
        position: usize,
        groups: &[i32],
        ends: &mut EndState,
    ) -> Option<usize> {
        if let Atom::Anchor(anchor, flags) = atom {
            return self
                .anchor(*anchor, *flags, position, ends)
                .then_some(position);
        }
        if let Atom::Reference(group, flags) = atom {
            let [start, end] = *groups.get(group.checked_mul(2)?..)?.first_chunk::<2>()?;
            let captured = self
                .text
                .get(usize::try_from(start).ok()?..usize::try_from(end).ok()?)?;
            let target_end = position + captured.len();
            if target_end > self.bounds.to {
                ends.hit = true;
                return None;
            }
            let target = &self.text[position..target_end];
            if *flags & abi::CASE_INSENSITIVE == 0 {
                return (captured == target).then_some(target_end);
            }
            let mut cursor = 0;
            while cursor < captured.len() {
                let (left, width) = point_at(captured, cursor);
                let (right, right_width) = point_at(target, cursor);
                if width != right_width || !classes::equivalent(left, right, *flags, self.case) {
                    return None;
                }
                cursor += width;
            }
            return Some(target_end);
        }
        if position >= self.bounds.to {
            ends.hit = true;
            return None;
        }
        let (point, width) = point_at(&self.text[..self.bounds.to], position);
        match atom {
            Atom::Canonical(literal) => literal.consume(
                &self.text[..self.bounds.to],
                position,
                self.case,
                &mut ends.hit,
            ),
            Atom::Composed(_) => unreachable!(),
            Atom::Rune(set) => set.contains(point, self.case).then_some(position + width),
            Atom::Dot(flags) => (*flags & abi::DOTALL != 0
                || !parse::line_terminator(point, *flags))
            .then_some(position + width),
            Atom::LineBreak => {
                let extra = point == 13 && self.at(position + 1) == Some(10);
                matches!(point, 10..=13 | 0x85 | 0x2028 | 0x2029)
                    .then_some(position + width + usize::from(extra))
            }
            Atom::Grapheme => {
                let rules = Grapheme::new(self.release);
                Some(rules.next(&self.text[..self.bounds.to], position))
            }
            Atom::Anchor(_, _) | Atom::Reference(_, _) => unreachable!(),
        }
    }

    fn at(self, position: usize) -> Option<u32> {
        self.text
            .get(position)
            .filter(|_| position < self.bounds.to)
            .copied()
            .map(u32::from)
    }

    fn anchor(self, anchor: Anchor, flags: i32, position: usize, ends: &mut EndState) -> bool {
        let multiline = flags & abi::MULTILINE != 0;
        let at_end = position == self.anchor_to;
        let at_start = position == self.anchor_from;
        let here = self.text.get(position).copied().map(u32::from);
        let previous = position
            .checked_sub(1)
            .and_then(|index| self.text.get(index))
            .copied()
            .map(u32::from);
        match anchor {
            Anchor::Start => at_start,
            Anchor::LastEnd => position == self.bounds.previous,
            Anchor::End => {
                ends.hit |= at_end;
                at_end
            }
            Anchor::LineStart => {
                if multiline && at_end {
                    ends.hit = true;
                    return false;
                }
                at_start
                    || multiline
                        && position > self.anchor_from
                        && previous.is_some_and(|point| parse::line_terminator(point, flags))
                        && !(flags & abi::UNIX_LINES == 0
                            && previous == Some(13)
                            && here == Some(10))
            }
            Anchor::LineEnd | Anchor::FinalEnd => {
                let line_break = position < self.anchor_to
                    && here.is_some_and(|point| parse::line_terminator(point, flags))
                    && !(flags & abi::UNIX_LINES == 0
                        && here == Some(10)
                        && previous == Some(13)
                        && position > self.anchor_from);
                let before_last_break = line_break
                    && (position + 1 == self.anchor_to
                        || here == Some(13)
                            && self.text.get(position + 1) == Some(&10)
                            && position + 2 == self.anchor_to);
                let multiple = matches!(anchor, Anchor::LineEnd) && multiline;
                if at_end || !multiple && before_last_break {
                    ends.hit = true;
                    ends.required = true;
                    true
                } else {
                    multiple && line_break
                }
            }
            Anchor::Word(wanted) => self.word_boundary(flags, position, ends) == wanted,
            Anchor::Grapheme => self.grapheme_boundary(position, ends),
        }
    }

    fn grapheme_boundary(self, position: usize, ends: &mut EndState) -> bool {
        let (begin, end) = if self.bounds.transparent {
            (0, self.text.len())
        } else {
            (self.bounds.from, self.bounds.to)
        };
        if position == begin {
            return true;
        }
        if position >= end {
            ends.hit = true;
            ends.required = true;
            return true;
        }
        if (0xd800..=0xdbff).contains(&self.text[position - 1])
            && (0xdc00..=0xdfff).contains(&self.text[position])
        {
            return false;
        }
        if self.release == 11 {
            let (left, _) = previous(self.text, position, 0);
            let (right, _) = point_at(self.text, position);
            return Grapheme::new(self.release).pair_boundary(left, right);
        }
        // Matcher.last starts at zero even for a region or find(index).
        // Reuse the same cluster end across search attempts and backtracking.
        let last = self.bounds.last;
        last < end && position >= *self.grapheme_end.get_or_init(|| {
            Grapheme::new(self.release).next(&self.text[..end], last)
        })
    }

    fn word_boundary(self, flags: i32, position: usize, ends: &mut EndState) -> bool {
        let (begin, end) = if self.bounds.transparent {
            (0, self.text.len())
        } else {
            (self.bounds.from, self.bounds.to)
        };
        let unicode = flags & abi::UNICODE_CHARACTER_CLASS != 0;
        let word = |point| {
            if unicode {
                classes::unicode_word(point, self.release)
            } else if self.release <= 17 {
                point == 95 || classes::query(point, self.release, Query::IsLetterOrDigit) != 0
            } else {
                classes::ascii_word(point)
            }
        };
        let left = if position > begin {
            let (point, offset) = previous(self.text, position, begin);
            word(point)
                || !unicode
                    && classes::query(point, self.release, Query::Type) == 6
                    && base_character(self.text, offset, begin, self.release)
        } else {
            false
        };
        let right = if position < end {
            let (point, _) = point_at(&self.text[..end], position);
            word(point)
                || !unicode
                    && classes::query(point, self.release, Query::Type) == 6
                    && base_character(self.text, position, begin, self.release)
        } else {
            ends.hit = true;
            ends.required = true;
            false
        };
        left != right
    }
}

fn previous(text: &[u16], position: usize, begin: usize) -> (u32, usize) {
    let mut at = position - 1;
    if (0xdc00..=0xdfff).contains(&text[at])
        && at > begin
        && (0xd800..=0xdbff).contains(&text[at - 1])
    {
        at -= 1;
    }
    (point_at(&text[..position], at).0, at)
}

fn base_character(text: &[u16], mut position: usize, begin: usize, release: i32) -> bool {
    while position > begin {
        let (point, at) = previous(text, position, begin);
        if classes::query(point, release, Query::Type) != 6 {
            return classes::query(point, release, Query::IsLetterOrDigit) != 0;
        }
        position = at;
    }
    false
}
