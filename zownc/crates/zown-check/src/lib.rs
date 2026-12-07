//! Static checker, a port of `zown/checker.py`.
//!
//! A finding is a definite unhandled fault or a violation of a static rule the
//! SPEC mandates. Inside `ty`, faults are the handled path and stay silent.
//! Patterns are read, never executed. See the Python module for the full
//! contract; this file follows it branch for branch.

use std::collections::{BTreeMap, BTreeSet};

use zown_ast::{Node, NodeKind, Pos};
use zown_parser::{parse, ParseError};
use zown_vm::is_builtin;

const NAME_UNRESOLVED: &str = "NAME_UNRESOLVED";
const CAP_DENIED: &str = "CAP_DENIED";
const BAD_PATTERN: &str = "BAD_PATTERN";
const NO_MATCH: &str = "NO_MATCH";
const TYPE_MISMATCH: &str = "TYPE_MISMATCH";

const PATTERN_TYPES: &[&str] = &[
    "int", "float", "str", "block", "cap", "width", "vec", "big", "res", "color", "node", "cur", "buf", "stm",
    "dc", "cx", "secret", "ls", "mp", "sc", "qu", "rg", "te", "ti", "bm", "pq", "bv",
];
const RES_PATTERNS: &[&str] = &["ok", "err"];
const VEC_CTORS: &[&str] = &["vf", "vd", "vi", "vu"];
const BOX_CTORS: &[&str] = &["rw", "cm"];
const INVOKING_OPS: &[&str] = &["@", ";", "??"];
const INVOKING_WORDS: &[&str] = &["gr", "ty", "gd", "gp", "vf", "vd", "vi", "vu", "rw", "cm"];

fn net_cap(op: &str) -> Option<&'static str> {
    match op {
        "~o" | "~s" | "~c" => Some("t"),
        "~l" | "~r" => Some("r"),
        _ => None,
    }
}

fn host_cap(name: &str) -> Option<&'static str> {
    match name {
        "fr" | "fw" | "mm" | "mo" | "ml" => Some("d"),
        "en" => Some("v"),
        "tm" => Some("c"),
        "rx" => Some("x"),
        _ => None,
    }
}

fn host_hint(op: &str) -> &'static str {
    match op {
        "fr" | "fw" | "mm" | "mo" | "ml" => "grant a path: $path$ [ ... ] gd",
        "en" => "grant it: `v [ ... ] gr",
        "tm" => "grant it: `c [ ... ] gr",
        "rx" => "grant it: `x [ ... ] gr",
        "~o" | "~s" | "~c" => "grant it: `t [ ... ] gr",
        "~l" | "~r" => "grant it: `r [ ... ] gr",
        "~w" => "grant it: `r [ ... ] gr and `t [ ... ] gr",
        _ => "run it inside a grant",
    }
}

/// One static finding. `render_lines` is the conformance format.
#[derive(Debug, Clone)]
pub struct Diag {
    pub code: &'static str,
    pub msg: String,
    pub op: Option<String>,
    pub cap: Option<String>,
    pub hint: String,
    pub pos: Pos,
    pub file: Option<String>,
}

/// Golden form: `CODE`, `CODE op`, or `CODE op cap`, one finding per line.
/// An empty list renders as `ok`.
pub fn render_lines(diags: &[Diag]) -> String {
    if diags.is_empty() {
        return "ok\n".into();
    }
    let mut out = String::new();
    for d in diags {
        out.push_str(d.code);
        if let Some(op) = &d.op {
            out.push(' ');
            out.push_str(op);
        }
        if let Some(cap) = &d.cap {
            out.push(' ');
            out.push_str(cap);
        }
        out.push('\n');
    }
    out
}

/// Parse and check. A lex/parse error is returned; findings are a (possibly
/// empty) list.
pub fn check_src(src: &str, file: Option<&str>) -> Result<Vec<Diag>, ParseError> {
    let nodes = parse(src)?;
    Ok(Checker::new(file).check(&nodes))
}

struct Checker {
    file: Option<String>,
    diags: Vec<Diag>,
    bound: BTreeSet<String>,
    grantable: BTreeSet<String>,
    uses_at: bool,
    offers: BTreeMap<String, BTreeSet<String>>,
    defined: BTreeSet<String>,
}

impl Checker {
    fn new(file: Option<&str>) -> Self {
        Checker {
            file: file.map(str::to_string),
            diags: Vec::new(),
            bound: BTreeSet::new(),
            grantable: BTreeSet::new(),
            uses_at: false,
            offers: BTreeMap::new(),
            defined: BTreeSet::new(),
        }
    }

    fn check(mut self, nodes: &[Node]) -> Vec<Diag> {
        self.collect_binds(nodes);
        self.collect_grantable(nodes);
        self.uses_at = self.uses_word(nodes, "ty");
        self.collect_offers(nodes);
        let none = BTreeSet::new();
        self.walk(nodes, Some(&none), false, None);
        self.diags
    }

    fn diag(
        &mut self,
        code: &'static str,
        msg: String,
        pos: Pos,
        op: Option<String>,
        cap: Option<String>,
        hint: &str,
    ) {
        self.diags.push(Diag {
            code,
            msg,
            op,
            cap,
            hint: hint.to_string(),
            pos,
            file: self.file.clone(),
        });
    }

    fn is_word(&self, node: Option<&Node>, word: &str) -> bool {
        match node {
            Some(Node {
                kind: NodeKind::Name(n),
                ..
            }) => n == word && !self.bound.contains(word),
            _ => false,
        }
    }

    fn is_op(node: Option<&Node>, sym: &str) -> bool {
        matches!(node, Some(Node { kind: NodeKind::Op(s), .. }) if s == sym)
    }

    fn uses_word(&self, nodes: &[Node], word: &str) -> bool {
        for n in nodes {
            if self.is_word(Some(n), word) {
                return true;
            }
            if let NodeKind::Blk(inner) = &n.kind {
                if self.uses_word(inner, word) {
                    return true;
                }
            }
        }
        false
    }

    fn collect_offers(&mut self, nodes: &[Node]) {
        for (i, n) in nodes.iter().enumerate() {
            if let NodeKind::Blk(inner) = &n.kind {
                self.collect_offers(inner);
            } else if let NodeKind::Op(op) = &n.kind {
                if op == "~l" && i >= 3 {
                    if let (NodeKind::Str(name), NodeKind::Str(proto)) =
                        (&nodes[i - 3].kind, &nodes[i - 2].kind)
                    {
                        self.offers.entry(name.clone()).or_default().insert(proto.clone());
                    }
                }
            }
        }
    }

    fn collect_binds(&mut self, nodes: &[Node]) {
        for n in nodes {
            match &n.kind {
                NodeKind::Bind(name) => {
                    self.bound.insert(name.clone());
                }
                NodeKind::Blk(inner) => self.collect_binds(inner),
                _ => {}
            }
        }
    }

    fn collect_grantable(&mut self, nodes: &[Node]) {
        if !self.bound.contains("gr") {
            self.scan_free_caps(nodes);
        }
        if !self.bound.contains("gd") && self.uses_word(nodes, "gd") {
            self.grantable.insert("d".into());
        }
    }

    fn scan_free_caps(&mut self, nodes: &[Node]) {
        for (i, n) in nodes.iter().enumerate() {
            if let NodeKind::Cap(name) = &n.kind {
                let nxt = at(nodes, i as isize + 1);
                if !(self.is_word(nxt, "rq") || self.is_word(nxt, "hv")) {
                    self.grantable.insert(name.clone());
                }
            } else if let NodeKind::Blk(inner) = &n.kind {
                self.scan_free_caps(inner);
            }
        }
    }

    fn walk(
        &mut self,
        nodes: &[Node],
        known: Option<&BTreeSet<String>>,
        in_at: bool,
        moved_in: Option<&BTreeSet<String>>,
    ) {
        let mut moved = moved_in.cloned().unwrap_or_default();
        for (i, n) in nodes.iter().enumerate() {
            match &n.kind {
                NodeKind::Name(name) => {
                    if name == "wd" && !self.bound.contains(name) {
                        if let Some(Node {
                            kind: NodeKind::Str(word),
                            ..
                        }) = at(nodes, i as isize - 1)
                        {
                            if wd_name(word) {
                                self.defined.insert(word.clone());
                            }
                        }
                    }
                    if name == "sy" && !self.bound.contains(name) && !in_at {
                        if let Some(nxt) = at(nodes, i as isize + 1) {
                            let reveal = match &nxt.kind {
                                NodeKind::Op(op)
                                    if matches!(op.as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=" | ".") =>
                                {
                                    Some(op.clone())
                                }
                                NodeKind::Name(w) if (w == "pr" || w == "s") && !self.bound.contains(w) => {
                                    Some(w.clone())
                                }
                                _ => None,
                            };
                            if let Some(shown) = reveal {
                                self.diag(
                                    TYPE_MISMATCH,
                                    format!("`{shown}` cannot reveal a secret"),
                                    nxt.pos,
                                    Some(shown),
                                    None,
                                    "a secret can be held, duplicated, or dropped",
                                );
                            }
                        }
                    }
                    if !self.bound.contains(name) && !is_builtin(name) && !self.defined.contains(name)
                    {
                        self.diag(
                            NAME_UNRESOLVED,
                            format!("`{name}` is never bound and is not a builtin"),
                            n.pos,
                            Some(name.clone()),
                            None,
                            "bind it with `:name`, or check the stdlib word list",
                        );
                    } else if moved.contains(name) && !is_builtin(name) && !in_at {
                        self.diag(
                            NAME_UNRESOLVED,
                            format!("`{name}` was moved out by '{name} above and not rebound"),
                            n.pos,
                            Some(name.clone()),
                            None,
                            "a bare name is a borrow; move it last, or rebind it",
                        );
                    }
                    if !self.bound.contains(name) && !in_at {
                        if let Some(cap) = host_cap(name) {
                            self.check_require(cap, n.pos, known, name);
                        }
                    }
                }
                NodeKind::Move(name) => {
                    if !self.bound.contains(name) {
                        self.diag(
                            NAME_UNRESOLVED,
                            format!("`'{name}`: {name} is never bound (builtins cannot be moved)"),
                            n.pos,
                            Some(format!("'{name}")),
                            None,
                            "bind it first: value :name",
                        );
                    } else if moved.contains(name) && !in_at {
                        self.diag(
                            NAME_UNRESOLVED,
                            format!("`'{name}`: {name} was already moved out above"),
                            n.pos,
                            Some(format!("'{name}")),
                            None,
                            "rebind it before moving it again",
                        );
                    }
                    moved.insert(name.clone());
                }
                NodeKind::Bind(name) => {
                    moved.remove(name);
                }
                NodeKind::Cap(name) => {
                    let nxt = at(nodes, i as isize + 1);
                    if self.is_word(nxt, "rq") && !in_at {
                        let pos = nxt.unwrap().pos;
                        self.check_require(name, pos, known, "rq");
                    }
                }
                NodeKind::Blk(_) => self.walk_block(nodes, i, known, in_at, &moved),
                NodeKind::Op(op) => {
                    if !in_at {
                        if let Some(cap) = net_cap(op) {
                            self.check_require(cap, n.pos, known, op);
                        } else if op == "~w" {
                            self.check_require("r", n.pos, known, op);
                            self.check_require("t", n.pos, known, op);
                        }
                    }
                    if op == "~c" && i >= 2 {
                        if let (NodeKind::Str(name), NodeKind::Str(proto)) =
                            (&nodes[i - 2].kind, &nodes[i - 1].kind)
                        {
                            if let Some(offered) = self.offers.get(name) {
                                if !offered.contains(proto) {
                                    self.diag(
                                        TYPE_MISMATCH,
                                        format!("`~c` protocol {proto} does not match the {name} listener"),
                                        n.pos,
                                        Some("~c".into()),
                                        None,
                                        "the listener's protocol literal and this one differ",
                                    );
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            let invoking = match &n.kind {
                NodeKind::Op(op) => INVOKING_OPS.contains(&op.as_str()),
                NodeKind::Name(name) => {
                    INVOKING_WORDS.contains(&name.as_str()) && !self.bound.contains(name)
                }
                _ => false,
            };
            if invoking {
                moved.clear();
            }
        }
    }

    fn walk_block(
        &mut self,
        nodes: &[Node],
        i: usize,
        known: Option<&BTreeSet<String>>,
        mut in_at: bool,
        moved: &BTreeSet<String>,
    ) {
        let blk = &nodes[i];
        let NodeKind::Blk(children) = &blk.kind else {
            return;
        };
        let ii = i as isize;
        let prev = at(nodes, ii - 1);
        let prev2 = at(nodes, ii - 2);
        let nxt = at(nodes, ii + 1);
        let nxt2 = at(nodes, ii + 2);
        let nxt3 = at(nodes, ii + 3);

        if Self::is_op(nxt, "??") {
            let subject_is_res = self.is_word(prev, "ty")
                && matches!(
                    prev2,
                    Some(Node {
                        kind: NodeKind::Blk(_),
                        ..
                    })
                );
            self.check_match_arms(blk, children, known, in_at, subject_is_res, moved);
            return;
        }

        let mut inherit: Option<&BTreeSet<String>> = Some(moved);
        let inner: Option<BTreeSet<String>>;
        if Self::is_op(nxt, "@") {
            inner = known.cloned();
        } else if Self::is_op(nxt, ";") {
            inner = known.cloned();
            inherit = None;
        } else if matches!(
            nxt,
            Some(Node {
                kind: NodeKind::Blk(_),
                ..
            })
        ) && Self::is_op(nxt2, ";")
        {
            inner = known.cloned();
        } else if Self::is_op(nxt, "?") && Self::is_op(nxt2, "@") {
            inner = known.cloned();
        } else if matches!(
            nxt,
            Some(Node {
                kind: NodeKind::Blk(_),
                ..
            })
        ) && Self::is_op(nxt2, "?")
            && Self::is_op(nxt3, "@")
        {
            inner = known.cloned();
        } else if self.is_word(nxt, "gd") {
            if let Some(known) = known {
                let mut set = known.clone();
                set.insert("d".into());
                inner = Some(set);
            } else {
                inner = None;
            }
        } else if self.is_word(nxt, "gr") {
            let cap_node = match prev {
                Some(Node {
                    kind: NodeKind::Int(_),
                    ..
                }) => prev2,
                other => other,
            };
            if let (
                Some(Node {
                    kind: NodeKind::Cap(cap),
                    ..
                }),
                Some(known),
            ) = (cap_node, known)
            {
                let mut set = known.clone();
                set.insert(cap.clone());
                inner = Some(set);
            } else {
                inner = None;
            }
        } else if self.is_word(nxt, "ty") {
            inner = known.cloned();
            in_at = true;
        } else if let Some(Node {
            kind: NodeKind::Name(name),
            ..
        }) = nxt
        {
            if (VEC_CTORS.contains(&name.as_str())
                || BOX_CTORS.contains(&name.as_str())
                || name == "gp")
                && !self.bound.contains(name)
            {
                inner = known.cloned();
            } else {
                inner = None;
                inherit = None;
            }
        } else {
            inner = None;
            inherit = None;
        }
        self.walk(children, inner.as_ref(), in_at, inherit);
    }

    fn check_require(
        &mut self,
        cap: &str,
        pos: Pos,
        known: Option<&BTreeSet<String>>,
        op: &str,
    ) {
        if let Some(known) = known {
            if !known.contains(cap) {
                let held = if known.is_empty() {
                    "nothing".to_string()
                } else {
                    known
                        .iter()
                        .map(|c| format!("`{c}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                let (msg, hint) = if op == "rq" {
                    (
                        format!(
                            "`{cap} is required here but the authority in scope is exactly {held}; this `rq` can never succeed"
                        ),
                        "run it inside a grant",
                    )
                } else {
                    (
                        format!("`{op}` needs `{cap}, and the authority in scope is exactly {held}"),
                        host_hint(op),
                    )
                };
                self.diag(
                    CAP_DENIED,
                    msg,
                    pos,
                    Some(op.to_string()),
                    Some(cap.to_string()),
                    hint,
                );
                return;
            }
        }
        if !self.grantable.contains(cap) && !self.uses_at {
            let (msg, hint) = if op == "rq" {
                (
                    format!("`{cap} is required but never granted anywhere in the program"),
                    "add a grant scope around the caller",
                )
            } else {
                (
                    format!("`{op}` needs `{cap}, which is never granted anywhere in the program"),
                    host_hint(op),
                )
            };
            self.diag(
                CAP_DENIED,
                msg,
                pos,
                Some(op.to_string()),
                Some(cap.to_string()),
                hint,
            );
        }
    }

    fn check_match_arms(
        &mut self,
        blk: &Node,
        children: &[Node],
        known: Option<&BTreeSet<String>>,
        in_at: bool,
        subject_is_res: bool,
        moved: &BTreeSet<String>,
    ) {
        if children.len() % 2 != 0 {
            self.diag(
                BAD_PATTERN,
                format!(
                    "match arms are [pattern][body] pairs; got {} blocks",
                    children.len()
                ),
                blk.pos,
                Some("??".into()),
                None,
                "",
            );
            return;
        }
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for pair in children.chunks(2) {
            let (pat, body) = (&pair[0], &pair[1]);
            match (&pat.kind, &body.kind) {
                (NodeKind::Blk(pnodes), NodeKind::Blk(bnodes)) => {
                    if let Some(label) = self.check_pattern(pat, pnodes, 0) {
                        seen.insert(label);
                    }
                    self.walk(bnodes, known, in_at, Some(moved));
                }
                _ => self.diag(
                    BAD_PATTERN,
                    "each match arm is [pattern] [body], both blocks".into(),
                    blk.pos,
                    Some("??".into()),
                    None,
                    "",
                ),
            }
        }
        let covered = seen.contains("any")
            || seen.contains("res")
            || (seen.contains("ok") && seen.contains("err"));
        if subject_is_res && !covered {
            let mut missing = Vec::new();
            if !seen.contains("ok") {
                missing.push("ok");
            }
            if !seen.contains("err") {
                missing.push("err");
            }
            missing.sort();
            self.diag(
                NO_MATCH,
                format!(
                    "a result must be handled exhaustively: no arm for {}",
                    missing.join(" and ")
                ),
                blk.pos,
                Some("??".into()),
                None,
                "add [err] and [ok] arms, or a default [any]",
            );
        }
    }

    fn check_pattern(&mut self, pat: &Node, nodes: &[Node], depth: u32) -> Option<String> {
        if nodes.is_empty() {
            self.diag(
                BAD_PATTERN,
                "a pattern holds exactly one token, got 0".into(),
                pat.pos,
                Some("??".into()),
                None,
                "use [int], [42], [$txt$], [ok], or [any]",
            );
            return None;
        }
        if nodes.len() == 1 && !matches!(nodes[0].kind, NodeKind::Blk(_)) {
            let n = &nodes[0];
            return match &n.kind {
                NodeKind::Name(s) if s == "any" => Some("any".into()),
                NodeKind::Int(_) | NodeKind::Float(_) | NodeKind::Str(_) => Some("lit".into()),
                NodeKind::Name(s)
                    if PATTERN_TYPES.contains(&s.as_str()) || RES_PATTERNS.contains(&s.as_str()) =>
                {
                    Some(s.clone())
                }
                NodeKind::Name(s) if depth > 0 => {
                    self.bound.insert(s.clone());
                    Some("destr".into())
                }
                other => {
                    let label = match other {
                        NodeKind::Name(s) | NodeKind::Op(s) | NodeKind::Cap(s) => s.clone(),
                        NodeKind::Bind(s) => format!(":{s}"),
                        NodeKind::Move(s) => format!("'{s}"),
                        NodeKind::Blk(_) => "blk".into(),
                        NodeKind::Int(v) => v.to_string(),
                        NodeKind::Float(v) => v.to_string(),
                        NodeKind::Str(s) => s.clone(),
                    };
                    self.diag(
                        BAD_PATTERN,
                        format!("unrecognized pattern `{label}`"),
                        pat.pos,
                        Some("??".into()),
                        None,
                        "a pattern is a type name, a literal, ok/err, or any",
                    );
                    None
                }
            };
        }
        for n in nodes {
            match &n.kind {
                NodeKind::Blk(_) if depth >= 1 => {
                    self.diag(
                        BAD_PATTERN,
                        "a destructure nests one level".into(),
                        pat.pos,
                        Some("??".into()),
                        None,
                        "a list element is an int, a string, or one list",
                    );
                }
                NodeKind::Blk(inner) => {
                    self.check_pattern(n, inner, depth + 1);
                }
                NodeKind::Name(s)
                    if s != "any"
                        && !PATTERN_TYPES.contains(&s.as_str())
                        && !RES_PATTERNS.contains(&s.as_str()) =>
                {
                    self.bound.insert(s.clone());
                }
                NodeKind::Name(_) | NodeKind::Int(_) | NodeKind::Float(_) | NodeKind::Str(_) => {}
                other => {
                    let label = match other {
                        NodeKind::Op(s) | NodeKind::Cap(s) => s.clone(),
                        _ => "pattern".into(),
                    };
                    self.diag(
                        BAD_PATTERN,
                        format!("unrecognized pattern `{label}`"),
                        pat.pos,
                        Some("??".into()),
                        None,
                        "a pattern position is a type, a literal, a name, or one nested list",
                    );
                }
            }
        }
        Some("destr".into())
    }
}

fn wd_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => chars.all(|c| c.is_ascii_alphanumeric()),
        _ => false,
    }
}

fn at(nodes: &[Node], i: isize) -> Option<&Node> {
    if i < 0 {
        None
    } else {
        nodes.get(i as usize)
    }
}
