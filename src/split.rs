//! Port of `wordSplitter.ts`: finds the cheapest way to break text such as `myHTTPserver2go` into known words.
use crate::uni::{self, L, LL, LU, M, class};

/// A piece of the split word. Offsets are bytes in the segment.
#[derive(Clone, Debug)]
pub struct Piece {
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub found: bool,
    len: usize,
}

type Pair = (u32, u32);

struct Break {
    offset: usize,
    pairs: [Option<Pair>; 3],
    count: usize,
}

const MAX_SKIPPED: usize = 16;
const MAX_ATTEMPTS: usize = 64_000;
const SOFT_HYPHEN: char = '\u{ad}';

/// Length of a possessive or plural ending such as `'s`, `ing` or `nth`, in the regex's order.
fn ending_len(c: &[char]) -> Option<usize> {
    let quote = matches!(c.first(), Some('\'' | '’')) as usize;
    for q in (0..=quote).rev() {
        for e in ["s", "d", "ings", "ing", "ies", "ed", "es", "e", "ning", "th", "nth"] {
            let n = e.len();
            if c.len() >= q + n && c[q..q + n].iter().copied().eq(e.chars()) && !c.get(q + n).is_some_and(|x| uni::is(*x, LL)) {
                return Some(q + n);
            }
        }
    }
    None
}

/// `c[0]` is the character before the word, or a line feed at the start of the segment.
fn word_breaks(c: &[char]) -> Vec<Break> {
    let n = c.len();
    let is = |i: usize, m: u8| i < n && class(c[i]) & m != 0;
    let mark = |i: usize| i + is(i, M) as usize;
    let mut out: Vec<Break> = vec![];
    let mut add = |offset: usize, pairs: &[(usize, usize)]| {
        let mut b = Break { offset, pairs: [None; 3], count: pairs.len() };
        pairs.iter().enumerate().for_each(|(i, p)| b.pairs[i] = Some((p.0 as u32, p.1 as u32)));
        out.push(b);
    };
    // aB
    let mut i = 1;
    while i < n {
        if is(i, LL) {
            // An optional mark is tried first, then given back.
            let j = mark(i + 1);
            if is(j, LU) {
                add(i, &[(j, j)]);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    // ABc
    let mut i = 1;
    while i < n {
        if is(i, LU) {
            let j = mark(i + 1);
            if is(j, LU) {
                let k = mark(j + 1);
                if is(k, LL) {
                    add(i, &[(j, j), (k, k)]);
                    i = k + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    let symbol = |i: usize, j: usize| [(i, j), (i, i), (j, j)];
    for i in 1..n {
        if matches!(c[i], '-' | '+' | '_' | '’' | '\'' | '`' | '.') || uni::is_js_space(c[i]) {
            add(i, &symbol(i, i + 1));
        }
    }
    let mut i = 1;
    while i < n {
        let mut j = i;
        while j < n && c[j].is_ascii_digit() {
            j += 1;
        }
        if j > i {
            add(i, &symbol(i, j));
        }
        i = j + 1;
    }
    for i in 1..n {
        if c[i - 1] == '\\' && matches!(c[i].to_ascii_lowercase(), 'a' | 'n' | 'r' | 'v' | 't' | 'b' | 'f') {
            add(i, &symbol(i, i + 1));
        }
    }
    for i in 1..n {
        if c[i] == SOFT_HYPHEN {
            add(i, &[(i, i + 1)]);
        }
    }
    // A quote at the start of a word, or after its first letter.
    let boundary = |i: usize| i == 0 || !is(i - 1, L | M) || (i == 1 && c[0] == '\n');
    for i in 1..n {
        if c[i] == '\'' {
            let letter = is(i - 1, L) && boundary(i - 1);
            let marked = i >= 2 && is(i - 1, M) && is(i - 2, L) && boundary(i - 2);
            if boundary(i) || letter || marked {
                add(i, &[(i, i + 1)]);
            }
        }
    }
    let mut i = 1;
    while i < n {
        let back = |i: usize| match i {
            i if i >= 1 && is(i - 1, LU) => Some(i - 1),
            i if i >= 2 && is(i - 1, M) && is(i - 2, LU) => Some(i - 2),
            _ => None,
        };
        if back(i).and_then(back).is_some()
            && let Some(len) = ending_len(&c[i..])
        {
            add(i, &[(i, i + len)]);
            i += len;
            continue;
        }
        i += 1;
    }
    out.sort_by_key(|b| b.offset);
    out
}

/// `/^[-.+\d_eE'`\\\s\u00AD]+$/`
fn ignorable(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| matches!(c, '-' | '.' | '+' | '0'..='9' | '_' | 'e' | 'E' | '\'' | '`' | '\\' | SOFT_HYPHEN) || uni::is_js_space(c))
}

#[derive(Clone, Copy)]
struct Candidate {
    parent: u32,
    i: usize,
    j: usize,
    bi: usize,
    bs: usize,
    pair: Option<Pair>,
    cost: usize,
    /// Expected cost, doubled to stay an integer.
    expected: usize,
    propagated: u32,
    text: u32,
}

#[derive(Clone, Copy)]
struct PathNode {
    next: u32,
    cost: usize,
    text: u32,
}

const NONE: u32 = u32::MAX;

/// Pairing heap with the same tie order as `PairingHeap.ts`.
#[derive(Default)]
struct Heap {
    nodes: Vec<(u32, u32, u32)>, // value, sibling, child
    root: Option<u32>,
}

impl Heap {
    fn push(&mut self, value: u32, less_eq: &impl Fn(u32, u32) -> bool) {
        let id = self.nodes.len() as u32;
        self.nodes.push((value, NONE, NONE));
        match self.root {
            Some(root) if !less_eq(value, self.nodes[root as usize].0) => {
                self.nodes[id as usize].1 = self.nodes[root as usize].2;
                self.nodes[root as usize].2 = id;
            }
            old => {
                self.nodes[id as usize].2 = old.unwrap_or(NONE);
                self.root = Some(id);
            }
        }
    }

    fn merge(&mut self, a: u32, b: u32, less_eq: &impl Fn(u32, u32) -> bool) -> u32 {
        let (top, low) = if less_eq(self.nodes[a as usize].0, self.nodes[b as usize].0) { (a, b) } else { (b, a) };
        self.nodes[top as usize].1 = NONE;
        self.nodes[low as usize].1 = self.nodes[top as usize].2;
        self.nodes[top as usize].2 = low;
        top
    }

    fn pop(&mut self, less_eq: &impl Fn(u32, u32) -> bool) -> Option<u32> {
        let root = self.root?;
        let (value, _, mut n) = self.nodes[root as usize];
        let mut pairs = vec![];
        while n != NONE {
            let s = self.nodes[n as usize].1;
            if s == NONE {
                pairs.push(n);
                break;
            }
            let next = self.nodes[s as usize].1;
            pairs.push(self.merge(n, s, less_eq));
            n = next;
        }
        self.root = pairs.pop();
        while let (Some(rest), Some(m)) = (self.root, pairs.pop()) {
            self.root = Some(self.merge(m, rest, less_eq));
        }
        Some(value)
    }
}

/// Splits the word at `start..end` of `segment`. `valid` gets the byte offset and the text of a piece.
pub fn split(segment: &str, start: usize, end: usize, valid: &mut dyn FnMut(usize, &str) -> bool) -> Vec<Piece> {
    let word = &segment[start..end];
    let mut chars = vec![uni::char_before(segment, start).unwrap_or('\n')];
    let mut bytes = vec![0usize];
    for (i, c) in word.char_indices() {
        chars.push(c);
        bytes.push(start + i);
    }
    bytes.push(end);
    let max = chars.len();
    let breaks = word_breaks(&chars);
    if breaks.is_empty() {
        return vec![Piece { start, end, text: word.to_owned(), found: valid(start, word), len: max - 1 }];
    }
    let soft = word.contains(SOFT_HYPHEN);
    let mut pieces: Vec<Piece> = vec![];
    let mut seen: rustc_hash::FxHashMap<(u32, u32), u32> = Default::default();
    let mut check = |pieces: &mut Vec<Piece>, a: usize, b: usize| -> u32 {
        *seen.entry((a as u32, b as u32)).or_insert_with(|| {
            let mut text = segment[bytes[a]..bytes[b]].to_owned();
            let mut found = ignorable(&text);
            if !found {
                found = valid(bytes[a], &text);
                if !found && soft && text.contains(SOFT_HYPHEN) {
                    text = text.replace(SOFT_HYPHEN, "");
                    found = valid(bytes[a], &text);
                }
            }
            pieces.push(Piece { start: bytes[a], end: bytes[b], text, found, len: b - a });
            (pieces.len() - 1) as u32
        })
    };
    let mut ends: Vec<Break> = breaks;
    ends.push(Break { offset: max, pairs: [None; 3], count: 0 });
    let breaks = ends;

    let mut whole = check(&mut pieces, 1, max);
    if !pieces[whole as usize].found {
        let trim = |c: &char| matches!(c, '\'' | '’' | '`' | '\\' | '-');
        let body = &chars[1..];
        let lead = body.iter().take_while(|c| trim(c)).count();
        let tail = body[lead..].iter().rev().take_while(|c| trim(c)).count();
        if lead + tail > 0 && lead + tail < body.len() {
            whole = check(&mut pieces, 1 + lead, max - tail);
        }
    }
    let penalty = |p: &Piece| if p.found { 0 } else { p.len };
    let whole_cost = if pieces[whole as usize].found { 0 } else { pieces[whole as usize].text.chars().count() };
    let mut paths = vec![PathNode { next: NONE, cost: 0, text: NONE }, PathNode { next: 0, cost: whole_cost, text: whole }];
    let mut known = vec![NONE; max + 1];
    known[max] = 0;
    known[1] = 1;
    let mut cands: Vec<Candidate> = vec![];
    let mut heap = Heap::default();

    fn less_eq(c: &[Candidate], a: u32, b: u32) -> bool {
        let (a, b) = (&c[a as usize], &c[b as usize]);
        (a.bi - a.bs).cmp(&(b.bi - b.bs)).then(a.expected.cmp(&b.expected)).then(b.i.cmp(&a.i)).then(a.j.cmp(&b.j)).is_le()
    }
    let make = |cands: &mut Vec<Candidate>, heap: &mut Heap, parent: u32, i: usize, mut bi: usize, mut bs: usize, cost: usize| -> usize {
        while bi < breaks.len() && breaks[bi].offset < i {
            bi += 1;
        }
        while bs < breaks.len() && breaks[bs].offset < i {
            bs += 1;
        }
        if bi >= breaks.len() || bs >= breaks.len() || bi - bs > MAX_SKIPPED {
            return 0;
        }
        let b = &breaks[bi];
        for k in 0..=b.count {
            let pair = if k < b.count { b.pairs[k] } else { None };
            let (j, expected) = match pair {
                None => (max, 2 * (cost + max - i)),
                Some((s, e)) => (e as usize, (2 * cost + (s as usize).wrapping_sub(i)).wrapping_add(2 * (max - e as usize))),
            };
            cands.push(Candidate { parent, i, j, bi, bs, pair, cost, expected, propagated: NONE, text: NONE });
            let id = (cands.len() - 1) as u32;
            heap.push(id, &|a, b| less_eq(cands, a, b));
        }
        b.count + 1
    };
    make(&mut cands, &mut heap, NONE, 1, 0, 0, 0);

    // Walk back to the root, remembering the cheapest suffix at each position.
    // The last path ID stored in known changes whenever any suffix improves.
    let mut revision = 0;
    let mut add_paths = |cands: &mut [Candidate], pieces: &[Piece], paths: &mut Vec<PathNode>, known: &mut [u32], mut c: Candidate| {
        let mut path = known[c.j];
        loop {
            let nc = if c.text == NONE { 0 } else { penalty(&pieces[c.text as usize]) };
            let cost = nc + if path == NONE { 0 } else { paths[path as usize].cost };
            paths.push(PathNode { next: path, cost, text: c.text });
            let id = (paths.len() - 1) as u32;
            if known[c.i] == NONE || paths[known[c.i] as usize].cost > cost {
                known[c.i] = id;
                revision = id;
            }
            if c.parent == NONE {
                return Some(id);
            }
            let parent = &mut cands[c.parent as usize];
            let existing = known[parent.j];
            path = if existing != NONE && paths[existing as usize].cost <= cost {
                // The same prefix joined to the same known suffix would rebuild
                // the same path. Keep the first result, including its tie order.
                if parent.propagated == revision {
                    return None;
                }
                parent.propagated = revision;
                existing
            } else {
                id
            };
            c = *parent;
        }
    };

    let mut max_cost = whole_cost + 1;
    let mut best_path = 1u32;
    let mut attempts = 0;
    while max_cost > 0 && attempts < MAX_ATTEMPTS {
        let Some(id) = heap.pop(&|a, b| less_eq(&cands, a, b)) else { break };
        attempts += 1;
        let mut best = cands[id as usize];
        if best.cost >= max_cost {
            continue;
        }
        let better = |paths: &[PathNode], f: u32, cur: u32| {
            let (a, b) = (paths[f as usize].cost, paths[cur as usize].cost);
            a < b || a == b && cur == 1 && f != 1
        };
        if let Some((i, j)) = best.pair {
            let (i, j) = (i as usize, j as usize);
            let parent_path = known[j];
            let parent_cost = if parent_path == NONE { 0 } else { paths[parent_path as usize].cost };
            if (i >= j || parent_cost == 0) && parent_cost + best.cost >= max_cost {
                continue;
            }
            if i > best.i {
                best.text = check(&mut pieces, best.i, i);
                best.cost += penalty(&pieces[best.text as usize]);
            }
            cands[id as usize] = best;
            if best.cost >= max_cost {
                continue;
            }
            if parent_path != NONE
                && let Some(f) = add_paths(&mut cands, &pieces, &mut paths, &mut known, best)
                && better(&paths, f, best_path)
            {
                best_path = f;
            }
            let parent = if best.text != NONE { id } else { best.parent };
            make(&mut cands, &mut heap, parent, j, best.bi + 1, best.bs, best.cost);
        } else {
            let made = make(&mut cands, &mut heap, best.parent, best.i, best.bi + 1, best.bs, best.cost);
            if made == 0 {
                if max > best.i {
                    best.text = check(&mut pieces, best.i, max);
                    best.cost += penalty(&pieces[best.text as usize]);
                }
                if best.cost >= max_cost {
                    continue;
                }
                let mut can = best;
                if best.text == NONE && best.parent != NONE {
                    can = cands[best.parent as usize];
                }
                can.j = max;
                if let Some(f) = add_paths(&mut cands, &pieces, &mut paths, &mut known, can)
                    && better(&paths, f, best_path)
                {
                    best_path = f;
                }
            }
        }
        let cost = paths[best_path as usize].cost + (best_path == 1) as usize;
        max_cost = max_cost.min(cost);
    }
    let mut result = vec![];
    let mut p = best_path;
    while p != NONE {
        let node = paths[p as usize];
        if node.text != NONE {
            result.push(node.text);
        }
        p = node.next;
    }
    if result.len() == 2 && result.iter().all(|r| !pieces[*r as usize].found) && uni::is_first_upper(&pieces[whole as usize].text) {
        result = vec![whole];
    }
    result.into_iter().map(|r| pieces[r as usize].clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheaper_suffix_revisits_a_shared_prefix() {
        let word = "new_fooBar_wrong";
        let pieces = split(word, 0, word.len(), &mut |_, text| text == "fooBar");
        let parts: Vec<_> = pieces.iter().map(|p| (p.text.as_str(), p.found)).collect();
        assert_eq!(parts, [("new", false), ("fooBar", true), ("wrong", false)]);
    }

    #[test]
    fn long_identifier_keeps_each_unknown_word() {
        let word = "abcxy_".repeat(17_000);
        let pieces = split(&word, 0, word.len(), &mut |_, _| false);
        assert_eq!(pieces.len(), 17_000);
        for (i, p) in pieces.iter().enumerate() {
            assert_eq!((p.start, p.end, p.text.as_str(), p.found), (6 * i, 6 * i + 5, "abcxy", false));
        }
    }
}
