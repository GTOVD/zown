# Zown Language Specification — v0.1 (Core)

Zown is an **AI-native, token-dense, stack-based** programming language. It is
designed to be written and read primarily by machines: control flow, stack
manipulation, and most operations are single ASCII characters, and every prebuilt
word is one character, or two, or three — never longer, and never a second name
for something another token already means. A program rarely needs identifiers at all.

This document defines the **v0.1 core** that the reference interpreter in this
repo actually implements (**Part I**, §1–§10). The longer-term vision (native
compilation, fast lanes, embedded graph DB, hot-swap, self-healing, and the full
sovereign-substrate architecture) is tracked in [`ROADMAP.md`](./ROADMAP.md) and
[`DESIGN.md`](./DESIGN.md). Where the original design notes contradicted
themselves, this spec is the authority and the contradictions are called out.

**Part II (§11–§20)** is the **v0.2 language surface** — the type primitives
(capabilities, full numerics, SIMD/tensor, network, crypto, UI/GPU), pattern
matching and result values, the no-undefined-behavior catalogue, and linear
bindings — frozen in
the spec and validated in the Python oracle *before* the native compiler is
built (`DESIGN.md` §1). Each section is marked **implemented** (oracle and/or
checker) or **design-only** (with its target milestone). Part II tokens are
**provisional**, pending a density audit; the design intent is stable even where a
specific symbol may change.

> File extension: `.zn` (we avoid `.z`, which collides with gzip's extension).

---

## 1. Execution model

Zown is **concatenative**: tokens are executed left to right against a single
**operand stack**. Literals push themselves; operators pop their inputs and push
their results. This is why variables are mostly unnecessary — intermediate values
live on the stack, costing zero tokens to name.

```
10 20 *        # push 10, push 20, multiply -> stack: [200]
```

### Values

| Type   | Example                | Notes                                        |
|--------|------------------------|----------------------------------------------|
| int    | `42`                   | **checked 64-bit** signed integer (`-2^63 .. 2^63-1`); a result outside the range is an `OVERFLOW` error, never a silent wrap |
| big    | `42 b` · `$digits$ b`  | arbitrary precision, exact, at most 1048576 bits; the explicit opt-in (§11) |
| float  | `3.14`                 | IEEE-754 binary64; whole-valued results that fit `int` collapse back to int |
| str    | `$hello$`              | bounded by `$ ... $`                          |
| block  | `[ ... ]`              | a first-class quotation (deferred code)       |

> **Changed in v0.2 (decision D1, 2026-09-07):** v0.1 made `int` arbitrary
> precision. Both native backends already used 64-bit integers and the
> "overflow is never silent" rule of §11 covers the difference, so the default is
> now a *checked* 64-bit int and `big` is the explicit unbounded type. No program
> in the conformance corpus observed the difference.

**Truthiness:** `0`, `0 b`, `0.0`, `""` (empty string), and the empty block are
false; everything else is true.

---

## 2. Lexical structure

The lexer is a two-state machine: **code mode** and **literal mode**.

- **Whitespace** (space, tab, CR, LF) separates tokens and is otherwise ignored.
  Symbols are self-delimiting, so `10 20*` and `10 20 *` lex identically.
- **Comments** start with `#` and run to end of line.
- **Strings**: a `$` flips into literal mode; bytes are swept verbatim until the
  next `$`. Escapes inside a string: `\$`, `\\`, `\n`, `\t`, `\r`, `\0`.
- **Numbers**: `[0-9]+` optionally followed by `.` + `[0-9]+`. A trailing `.`
  with no following digit is the **print** operator, not a decimal point — so
  `5.` means "push 5, print", while `5.5` is a float. An integer literal must
  fit `int` (`≤ 9223372036854775807`; literals are unsigned — `_` negates at run
  time), else it is a lex-time `OVERFLOW`; write larger values as a digit string
  and convert: `$99999999999999999999$ b`.
- **Identifiers**: `[A-Za-z][A-Za-z0-9]*`. (No `_`; `_` is the negate operator.)
- **Binding**: `:name` — a `:` immediately followed by an identifier.
- **Move**: `'name` — an apostrophe immediately followed by an identifier (v0.2,
  §20). **Capability**: `` `name `` (v0.2, §12).

---

## 3. Naming & binding

Zown keeps the brainstorm's `:name` / `name` / `@` triad, made fully consistent:

| Form     | Meaning                                                              |
|----------|----------------------------------------------------------------------|
| `:name`  | Pop the top value and bind `name` to it.                             |
| `name`   | Push the value bound to `name` (a **borrow**: the binding stays). If unbound but a **builtin word**, run it. |
| `'name`  | **Move** (v0.2, §20): push the value bound to `name` and **unbind** it. `NAME_UNRESOLVED` if there is no live binding (builtins cannot be moved). |
| `@`      | Pop a block and execute it.                                          |

```
[$Hi$.]:h    # bind the block to h
h@           # push h (the block), then invoke it  -> prints "Hi"
5:x x x +    # x=5; push x twice; add -> [10]
```

Resolution order for a bare identifier: **user binding first, then builtin word.**
A user binding therefore shadows a stdlib word of the same name.

---

## 4. Operators (single/double ASCII)

### Arithmetic
| Op  | Meaning           | Notes                                            |
|-----|-------------------|--------------------------------------------------|
| `+` | add               | numbers only. Two strings concatenate with `ct`  |
| `-` | subtract          | numbers only                                     |
| `*` | multiply          | numbers only. `str count rp` repeats a string    |
| `/` | divide            | error `DIV_ZERO` on `/0`                          |
| `%` | modulo            | error `DIV_ZERO` on `%0`                          |
| `_` | negate (unary)    | `5 _` -> `-5`                                     |

> **Resolved contradiction:** the notes used `*` for multiply, for looping, and
> for repeating a string. In Zown, `*` is multiply only. Looping is `;` (§6).
> Repeating a string is the word `rp`. `+` is add only; joining two strings is
> the word `ct`. A dot between two digit runs is a float literal (`5.5`); the
> print operator is the token `.` only when it is not part of that literal
> (`5.` prints 5).

### Comparison & logic (push `1`/`0`)
| Op   | Meaning            |
|------|--------------------|
| `==` | equal              |
| `!=` | not equal          |
| `<`  | less than          |
| `>`  | greater than       |
| `<=` | less or equal      |
| `>=` | greater or equal   |
| `&&` | logical and        |
| `||` | logical or         |
| `!`  | logical not        |

> **Resolved contradiction:** `=` was listed as both "dup" and "equals". In Zown,
> `=` is **dup**; equality is `==`.

### Stack manipulation
| Op  | Meaning                                  |
|-----|------------------------------------------|
| `=` | dup — duplicate the top value            |
| `,` | drop — discard the top value             |
| `\` | swap — exchange the top two values       |
| `&` | over — copy the second value to the top  |

### I/O
| Op  | Meaning                                   |
|-----|-------------------------------------------|
| `.` | pop and print the value, plus a newline   |

### Lanes (SPEC §22)
| Op | Meaning |
|----|---------|
| `~m` | register the block underneath as the input lane |
| `~n` | register the block underneath as the net lane |
| `^` | queue the block underneath on the compute pool |
| `\|` | send the top value into the running lane's pipe |

`||` is still logical or. The lexer takes the two-character operator first, so `|` is the pipe and `||` is or. A `~name` is one token. `~m` and `~n` are lanes. The stream and bundle operators are §14. Any other name is `UNSUPPORTED`.

---

## 5. Symbols kept open

`|`, `~`, and `^` are the lane operators (§22). The characters below are still unused. Writing one is a lex error, so it stays free:

| Symbol | Reserved for |
|--------|----------------|
| `( )` | tuples / grouping |
| `{ }` | inline control-flow bodies |
| `#` | a comment to the end of the line |

---

## 6. Control flow

Control flow is built from **blocks + operators**.

### Conditional — select then invoke
`?` is a **selector**: it pops `else`, `then`, and a condition, and pushes the
chosen block. It does **not** run it — follow with `@`:

```
cond [then] [else] ? @
```

For an if-with-no-else, use an empty else block: `cond [then] [] ? @`.

```
x 1 == [$Yes$.] [$No$.] ? @
```

### Loop — while
`;` pops a **body** block and a **condition** block, then runs the body while the
condition evaluates truthy:

```
[cond] [body] ;
```

```
0:c [ c 3 < ] [ c . c 1 + :c ] ;   # prints 0,1,2
```

---

## 7. Standard library (token-dense words)

Builtins are auto-executing words. Each replaces a verbose legacy method. The
canonical list lives in [`zown/builtins.py`](../zown/builtins.py) (`WORDS`), which
also feeds the manifest generator. A builtin returns a value or raises a `.zerr`.
It does not return null. `tests/test_zown.py` names every word, so a new one
is reviewed before it ships.

| Word  | Alias     | Effect                                       |
|-------|-----------|----------------------------------------------|
| `ln`  | length    | length of a string (chars) or block (nodes)  |
| `tr`  | trim      | strip surrounding whitespace                 |
| `up`  | upper     | uppercase a string                           |
| `lo`  | lower     | lowercase a string                           |
| `rv`  | reverse   | reverse a string                             |
| `pr`  | print_raw | print with no trailing newline               |
| `ab`  | abs       | absolute value                               |
| `mx`  | max       | max of the top two numbers. Defined in `std/core.zn` |
| `mn`  | min       | min of the top two numbers. Defined in `std/core.zn` |
| `sq`  | sqrt      | square root                                  |
| `pw`  | pow       | `base exp pw` -> base**exp                   |
| `fl`  | floor     | floor                                        |
| `ce`  | ceil      | ceiling                                      |
| `rd`  | round     | round to nearest int                         |
| `s`   | to_str    | convert top value to its string form         |
| `n`   | to_num    | parse a string into a number (`OVERFLOW` beyond `int`) |
| `b`   | big       | convert an int / whole float / digit string to a `big` (§11). Not a vector prefix |
| `dp`  | depth     | push the current stack depth                 |
| `rt`  | rot       | rotate top three (`a b c -> b c a`)          |
| `cl`  | clear     | clear the whole stack. Defined in `std/core.zn` |
| `ct`  | concat    | concatenate two strings (`a b ct`). Both must already be strings |
| `cq`  | ct-equal  | compare two strings or two bufs, reading every byte of the longer one. Pushes 1 or 0. A freed buf is `BOUNDS`. WASM refuses it |
| `rp`  | repeat    | `str count rp` repeats the string; a count `<= 0` yields `""` |
| `hw`  | cpus      | push the CPU count (`ZOWN_CPUS` overrides the host) |
| `lc`  | lanes     | `n lc` sets the real-time slot request and pushes the grant (§22) |
| `rn`  | run_ticks | `k rn` runs k scheduler ticks |
| `pm`  | pull_in   | pull one value from the input lane pipe |
| `pn`  | pull_net  | pull one value from the net lane pipe |
| `ws`  | steals    | push how many times a worker stole a job |
| `sg`  | trace     | push the lane trace |
| `wd`  | word      | `[body] $name$ wd` registers an auto-running word |
| `ts`  | test      | `[body] ts` — the body leaves one truthy value |
| `pp`  | prop      | `k [body] pp` repeats that check `k` times |

A prebuilt word is the shortest free spelling that still has one meaning: one
character, then two, then three. `cl` is two because `c` is the standard
clock capability. There is no second stack word for any row above. The manifest
carries the long alias; the source does not.

`mx`, `mn`, and `cl` are Zown, in [`zown/std/core.zn`](../zown/std/core.zn).
The VM loads that file at startup and `wd` registers each block as an
auto-running word. A user `:mx` still shadows it. A trap inside the block is
reported with the word as `op` (`TYPE_MISMATCH mx`, not `TYPE_MISMATCH >`).
`ab` stays a host word: `<` cannot tell `-0.0` from `0.0`, and `ab` must.

`[body] $name$ wd` registers a word. `$name$` is a letter followed by letters
or digits. `[body] ts` runs a test: the body must leave exactly one truthy
value, or the trap is `TEST_FAIL` (`ts`) or `BOUNDS` when the depth is wrong.
`k [body] pp` does that `k` times (`k` is an `int` ≥ 0). `0` repetitions do
not run the body.

---

## 8. Diagnostics (`.zerr` packets)

Errors are structured payloads, not prose. Every error carries a deterministic
recovery **code**, the source position, a **stack snapshot**, and a dense
**hint**, so an AI agent can self-heal deterministically. Run with `--zerr` to
emit JSON instead of the human form.

Recovery codes: `REPAIR_SYNTAX`, `STACK_UNDERFLOW`, `TYPE_MISMATCH`,
`NAME_UNRESOLVED`, `DIV_ZERO`, `BOUNDS`, `NOT_CALLABLE`, `UNSUPPORTED`
(v0.1), plus `OVERFLOW`, `NO_MATCH`, `BAD_PATTERN`, `TEST_FAIL`, and the security codes of
§18 (v0.2). `kind` is `lex`, `parse`, `run`, `sec` (security), or `check`
(a static finding from the checker, §12/§16 — emitted *before* execution).

**Check-before-run.** `zown run` is gated by the static checker: a program with
any static finding is **rejected before a single node executes**, the findings
are reported as `check` packets (a JSON array under `--zerr`), and the process
exits with status **2**. Status 1 is a lex/parse/runtime `.zerr`; 0 is success.
The distinct status lets a pipeline route a rejected program back for rework
rather than treating it as a crash. `--unchecked` bypasses the gate for
debugging only. (The reference VM API, `VM.run_src`, is the *runtime* oracle and
is not gated; the conformance runners exercise it directly.)

```json
{
  "zerr": "0.2",
  "kind": "run",
  "code": "STACK_UNDERFLOW",
  "msg": "`+` needs a value but the stack is empty",
  "op": "+",
  "pos": { "line": 1, "col": 3, "offset": 2 },
  "stack": [],
  "hint": "push a value before this operator",
  "file": "bad.zn"
}
```

---

## 9. Shadow manifest (`<file>.zn.json`)

Raw Zown stays microscopic; the manifest is the architectural index that maps
each short name to an `alias`, a prose `desc`, and an `ai_hint` describing how to
modify it safely. `zown manifest file.zn` scans the file and merges discoveries
into the manifest **without** clobbering descriptions you've already written.

`zown doc file.zn` prints the fields that scan stored. It does not write the
sidecar. `module.sig` prints as `null` unless a signature is already stored or
`ZOWN_SIGN` is a 64-hex seed. The command does not invent one.

`zown lsp` speaks JSON-RPC 2.0 on stdin, framed with `Content-Length`.
Diagnostics are the human text of `zown check`. The check command's summary
line (`N issue(s)` or `ok:`) is not a diagnostic. Go to definition returns the
`:name` that binds a user name under the cursor; a builtin has none. Formatting
is one edit from `zown fmt`. There is no code action and no speculative fix.

`zown pkg file.zpkg` reads a JSON object with `name` and `deps`. Each
dependency is `zown:` plus 64 hex digits, the BLAKE3 `~f` uses for a published
string. The command walks a directory — the package's own, or `--root` — and
prints the hash and the relative path of the file with those bytes. Two files
with one hash yield the lexicographically smaller path. A missing hash is
`BOUNDS`. A file that is not that JSON shape is `TYPE_MISMATCH`. This is a
local directory, not a registry.

---

## 10. Grammar (EBNF, informal)

```
program  = { node } ;
node     = int | float | str | block | name | bind | move | cap | op ;
block    = "[" { node } "]" ;
bind     = ":" ident ;
move     = "'" ident ;          (* v0.2, §20 *)
cap      = "`" ident ;          (* v0.2, §12 *)
name     = ident ;
int      = digit { digit } ;
float    = digit { digit } "." digit { digit } ;
str      = "$" { char | escape } "$" ;
op       = "+" | "-" | "*" | "/" | "%" | "_"
         | "==" | "!=" | "<" | ">" | "<=" | ">=" | "&&" | "||" | "!"
         | "=" | "," | "\" | "&"
         | "." | "@" | "?" | ";" | "??"
         | "|" | "^" | "~" ident ;
ident    = letter { letter | digit } ;
```

---

# Part II — Planned language surface (v0.2 design)

Sections below are **implemented** in the oracle where they say so, and
**design-only** where they say so. The native compiler consumes the implemented
surface. The density audit (2026-10-24) froze the tokens: each one has a single
meaning, and every prebuilt word is at most three characters.

Two principles carry over from Part I and govern every addition:

- **Density first.** A symbol beats a word; a 1–2 char word beats a long one. When
  this spec writes a long name (e.g. `net-send`), the real program uses a dense
  token and the **shadow manifest** carries the long name. See `MANIFEST.md` v2.
- **Safe by construction.** Types make illegal states unrepresentable;
  capabilities make unauthorized access untypeable.

## 11. Numeric model

Three scalar kinds, one rule: **overflow is never silent.** The Rust VM
implements this section, including `b`, width policy, and vectors
(M8d-ii/iii). WASM `int` arithmetic still wraps; that is M8d-iv.

| Kind | Representation | Overflow behavior |
|------|----------------|-------------------|
| `int` (default) | checked 64-bit signed | a result outside `[-2^63, 2^63-1]` is a run-time `OVERFLOW` (op `+ - * _ pw ab fl ce rd n`); a literal outside it is a lex-time `OVERFLOW` |
| `big` | arbitrary precision | cannot overflow; exact |
| `float` | IEEE-754 binary64 | overflows to `±inf` (a value); `nan` is a value; converting a non-finite float to an integer traps (§19) |

**Promotion.** `int ∘ int → int` (checked). Any `big` operand makes the result
`big` (exact). Any `float` operand makes the result `float` (a `big` too large
for a float is `OVERFLOW`). `/` keeps an exact integral quotient integral (`10 b
5 /` → `2 b`, `10 5 /` → `2`) and yields a float otherwise. Comparisons and
literal `??` patterns compare by value across the three kinds (`5 b 5 ==` → `1`);
type patterns do not (`[int]` does not match a big).

**Native `big` (decision D7, 2026-10-24).** The bits are a sign and a
little-endian vector of base-2^32 limbs: no leading zero limb, and zero is
non-negative. That is the representation in `zown-vm` (`BigInt`). It is not a
language-visible encoding; programs only see the decimal form and the `big`
type. A WASM payload for `big` is an index into a side table (tag 4 in
[`WASM.md`](./WASM.md)), because a limb vector does not fit in one `i64`.

**`b` — the big constructor — implemented (M8c-i, oracle).** `v b` converts an
int, a whole float, a big (no-op), or a **string of digits** — which is how a
literal beyond the int range is written: `$99999999999999999999$ b`. Whole floats
print as integers only while they fit `int`; larger whole floats keep float
notation (`1e+30`); `inf`, `-inf`, `nan` print as such and `n` parses them.

| Class | Types |
|-------|-------|
| signed int | `i8 i16 i32 i64 ix` — the suffix is the bit width; `ix` is 128 because `i128` is four characters |
| unsigned int | `u8 u16 u32 u64 ux` — `ux` is unsigned 128 |
| pointer-size | `iz` `uz` — signed and unsigned pointer width. This oracle is 64 bits, so `iz` has the range of `i64` and `uz` has the range of `u64`. The words are not `i64` and `u64` |
| float | one kind, `float` (binary64). A narrower float, if it is ever added, will not be spelled `f32` — that digit shape belongs to widths, and `vf` is already the f32×4 vector |
| exact | `dc` (checked decimal), `big` (arbitrary precision — the `b` word), `cx` (a Gaussian integer, two checked components) |

#### Fixed-width arithmetic — **implemented (M7c-i, oracle)**

The width names above are **words that push a width tag**. A *policy word* then
reduces the value below it into that width, so overflow is always an explicit
choice rather than a silent surprise:

```
n width wr   # wrap   — two's-complement modulo 2**bits
n width st   # sat    — clamp to the width's [min..max]
n width ck   # check  — pass through, or raise OVERFLOW if it won't fit
```

```
300 u8 wr .      # 44     (300 mod 256)
200 _ i8 st .    # -128   (clamped to i8 min)
256 u8 ck        # zerr[OVERFLOW]: 256 does not fit u8 [0..255]
```

Policy words are integer-only (a fractional float is a `TYPE_MISMATCH`); a `big`
input is reduced like any integer. **The result's type is decided by the width,
not the value:** widths whose entire range fits `int` (`i8…i64`, `u8…u32`) yield
an `int`; the others (`u64`, `ix`, `ux`, `uz`) yield a `big` — so `5 u64 ck` is
`5 b`, and the type is static. `iz` fits in `int`, the same rule as `i64`.
`5 uz ck` is a `big`. `5 iz ck` is an `int`.

#### Decimal and complex — **implemented (M28, oracle + Rust VM)**

`dc` and `cx` are their own words. They are not `float` and they are not `b`.

`v dc` accepts an `int`, a `big` whose coefficient fits `int`, or a decimal string (`$1.50$`, `$-2$`). A digit is required on both sides of a dot. The scale is the number of digits after the dot, and it is at most 18. A larger scale, or a coefficient outside `int`, is `OVERFLOW`. A `float` is `TYPE_MISMATCH`. The value prints with exactly `scale` digits after the dot, so `$1.50$ dc` prints `1.50` and `5 dc` prints `5`. `1.50` and `1.5` compare equal.

`re im cx` builds a Gaussian integer. Each component is an `int`. It prints as `cx(re im)`.

`+`, `-`, `*`, and `_` on two decimals or two complexes stay inside that type. A coefficient or component that does not fit `int` is `OVERFLOW`. A decimal product whose scale exceeds 18 is `OVERFLOW`. Mixing a decimal or a complex with an `int`, a `float`, or a `big` is `TYPE_MISMATCH`. `<` orders decimals by value. A complex has no order. `/` and `%` are not defined for either type.

### Vector / SIMD types — **implemented (M7c-ii, oracle)**

Lane-typed values that will lower to native SIMD (SSE/AVX/NEON, chosen by target).
A constructor word evaluates a block to produce its lanes:

```
vf   = f32 x4      vd = f64 x2
vi   = i32 x4      vu = u8 x16
[ 1 2 3 4 ] vi               # build an i32x4
[ 1 2 3 4 ] vi [ 10 20 30 40 ] vi va    # vi(11 22 33 44)
[ 1 2 3 4 ] vi vh .          # 10   (horizontal sum -> scalar)
[ 7 8 9 10 ] vi 2 at .       # 9    (lane 2)
```

Every vector word starts with `v` and is two characters. The number in `i8` or
`u64` is a bit width, so a vector is not spelled `i4` or `b16` (`b` is already
the big-integer word). Elementwise ops are `va` `vs` `vm`, the horizontal sum is
`vh`, and the lane index is `at`. They are words rather than `v+` because an
identifier cannot contain an operator character. Ops require matching vector
types (else `TYPE_MISMATCH`); integer lanes wrap to their width, the same rule
as scalar fixed-width ints.

> Oracle limitation: float lanes are stored as f64; the oracle does not model f32
> rounding. Lane count, type compatibility, and integer wrap are the observable
> semantics frozen here — exact f32 behavior is the native backend's job (M9).

### Tensor types

N-dimensional typed arrays over the same lane types, mapping to CPU or GPU memory;
the substrate for on-device ML inference (`DESIGN.md` §8). Design-only for now.

## 12. Capabilities & the security model

**Zero authority by default.** A program holds no capabilities until granted one.
Capabilities are unforgeable, scoped, revocable tokens tracked by the type checker
— you cannot fabricate or smuggle one (`DESIGN.md` §2).

Provisional dense form: a capability sigil **`` ` ``** introduces a 1-char cap
code; the manifest maps the code to its full name + scope.

| Code | Capability | Notes |
|------|-----------|-------|
| `` `t `` | net-send | scopable: `` `t rate:1000/s ``. Not `` `s ``: the word `s` is `to_str` |
| `` `r `` | net-recv | |
| `` `d `` | disk | path-scoped at grant time |
| `` `g `` | gpu-compute | |
| `` `p `` | spawn-process | |
| `` `k `` | secret | gates `Secret[T]` |
| `` `c `` | clock | wall + monotonic. `tm` reads it (§23) |
| `` `v `` | environment | one-name lookup. `en` reads it (§23). Not a dump |
| `` `x `` | sensor | sub-scoped: `sensor:gps`, camera/mic explicit |
| `` `e `` | secure-enclave | TPM/TrustZone/SGX |

A block's required capabilities live in its **manifest** entry (`caps`), not in the
source — the source stays dense:

```
[ ... ] :get        # manifest: get.caps = ["`t","`r"]
```

A call that uses a capability it was not granted fails to type (or traps with a
`CAP_DENIED` security `.zerr`, §18).

### Runtime mechanism (implemented in the oracle)

The capability *runtime* is live in the Python reference today (PLAN M7a). A
capability token is a first-class value pushed by the `` ` `` sigil; three words
move authority through the stack. A program starts with **zero** grants.

| Word | Form | Effect |
|------|------|--------|
| `gr` | `` `cap [body] gr `` | run `body` with `` `cap `` granted, then restore prior authority. `` `cap N [body] gr `` allows `N` uses (`rq` and each host word that needs the cap; `hv` does not count). A further use is `CAP_DENIED` (kind `sec`). `N < 0` is `TYPE_MISMATCH`. The count is for that grant, not per tick |
| `rq` | `` `cap rq `` | assert `` `cap `` is granted; raise `CAP_DENIED` (kind `sec`) if not |
| `hv` | `` `cap hv `` | push `1` if `` `cap `` is granted, else `0` (non-fatal probe) |

```
`t hv .                          # 0  -> no authority by default
`t [ `t rq $send-ok$ . ] gr      # grant net-send for this block only
`t hv .                          # 0  -> authority restored after the block
```

Grants nest and unwind independently. Privileged stdlib operations (net, disk,
GPU, …) will gate on `rq` for their capability, so "zero authority by default"
holds uniformly. Capability *scoping* (rate/path sub-scopes) arrives with the
capability type work in M8c+; `rq` remains the runtime check, and the static
checker below rejects the failures it can prove before the program runs.

### Static capability flow — **implemented (M8b, checker)**

`zown check` reports a `` `c rq `` as a compile-time `CAP_DENIED` (kind `check`,
`op: "rq"`, `cap: "c"` — the same packet shape as the runtime error) whenever it
can **prove** the capability is not granted at that point. The checker's contract
is *if this node executes, it definitely faults*: it never reasons about whether
a node is reached (dead branches are still checked), and it never reports a
`rq` that could succeed on some execution. Zero false positives is the invariant
every runnable program in the conformance corpus guards.

Because a grant has **dynamic extent** — `gr` holds the capability only while it
invokes its block — flow is not lexical scope. Two facts are provable:

1. **Exact authority.** Top-level code runs with exactly **zero** grants. A block
   literal that is *anchored* — consumed inline by `@`, `;`, `? @`, `??`, a SIMD
   constructor (`vf vd vi vu`), or `gr` — runs with exactly the enclosing
   authority, plus `c` for the literal form `` `c [ ... ] gr ``. Inside such
   blocks the granted set is still exact, so `c ∉ set` is a definite denial.
2. **Never granted.** Capability values are created only by `` ` `` literals, and
   `gr` needs one on the stack. A literal immediately consumed by `rq`/`hv` can
   never reach `gr`; if no *free* `` `c `` literal exists anywhere in the program,
   `c` can never be granted and every `` `c rq `` is denied — wherever it sits.

Anything else makes authority *unknown* and only rule 2 applies inside: a block
bound to a name, left on the stack, selected by `?` without an immediate `@`, or
granted a capability that arrived through a name. A user binding named `rq`,
`gr`, or `hv` shadows the builtin and is honored (a shadowed `gr` means nothing
can ever be granted).

```
`s rq                              # check: CAP_DENIED — top level holds nothing
`r [ `s rq ] gr                    # check: CAP_DENIED — authority is exactly {`r}
`s [ `s rq ] gr  `s rq             # check: CAP_DENIED on the trailing rq only
[ `s rq ] :send   `s [ send @ ] gr # clean — dynamic extent; send runs under `s
[ `s rq ] :send   `r [ send @ ] gr # check: CAP_DENIED — `s is never granted anywhere
```

Goldens: `conformance/check/` (`python3 conformance/check.py`).

**Hygiene types:** `Secret[T]` (auto-zeroing, never logged/serialized/`.zerr`'d),
constant-time `ct-eq`, a single secure-RNG primitive (distinct type from the
fast non-secure PRNG), and capability-level rate limiting.

## 13. Crypto & identity types — *algorithms run (M21); the types do not*

> The algorithms are the words in §23. They operate on `buf` bytes. `Key`,
> `Sig`, `Hash`, and `NodeID` are still not separate value kinds. `ni` stays
> the BLAKE3 id from §24. A stand-in cipher is not used.

First-class types the type system understands (not raw byte arrays):

| Type | Meaning |
|------|---------|
| `Key` | Ed25519/X25519 key (public or, gated by `` `k ``, secret) |
| `Sig` | a signature |
| `Hash` | a BLAKE3 content hash (256-bit) |
| `NodeID` | 128-bit identity derived from a public key (= IPv6 address) |

Defaults are fixed and hard to misuse: BLAKE3 (hash), ChaCha20-Poly1305
(symmetric), Ed25519 (sign), X25519 (exchange). One algorithm per purpose.

## 14. Network primitives (`~` family) & protocol-as-type

> `~m` and `~n` are the real-time lanes (§22). `~p` and `~f` publish and fetch
> a BLAKE3-addressed bundle (§24). `~o` `~s` `~r` `~c` `~l` `~w` are TCP on
> `[::1]` (M25). QUIC is not this transport. Any other `~name` is one token
> and traps `UNSUPPORTED`.

The reserved `~` family (Part I §5) becomes the network/lane surface. A connection
targets an **interface**, not an IP; the runtime resolves which peer provides it
(`DESIGN.md` §3). On-device (`~l`) and remote share one interface.

| Token | Meaning |
|-------|---------|
| `~o` | `$::1$ port ~o` connects. Needs `` `t ``. Any other host is `BOUNDS` |
| `~s` | `stream $text$ ~s` sends one frame. Needs `` `t ``. The stream stays |
| `~r` | `stream ~r` reads one frame and pushes the string. Needs `` `r ``. The stream stays |
| `~c` | `$name$ $proto$ ~c` connects to a name `~l` registered. Needs `` `t `` |
| `~l` | `$name$ $proto$ port ~l` listens on `[::1]` and accepts one peer. Needs `` `r `` |
| `~w` | `port ~w` accepts two peers and forwards one frame each way. Needs `` `r `` and `` `t `` |
| `~n` `~m` | network / input real-time lanes — **implemented** (§22). Not a stream send |
| `~p` | publish a string bundle; push its BLAKE3 hex — **implemented** (§24) |
| `~f` | fetch a bundle by that hex — **implemented** (§24) |

A frame is a 4-byte big-endian length and then that many bytes. The length is at most 1048576. The bytes are UTF-8:

```
<trace>
<count>
<name> <value>
<message>
```

`<count>` is how many wants follow, in the order they were declared. Each want is one line, two words. `<message>` is the rest of the text and may contain newlines. `~s` sends the sender's trace (`-` until `td`) and its wants, then logs `send` with the message's byte length. `~r` sets the receiver's trace, installs those wants (an existing name keeps its place), logs `recv` with that length, and pushes the message. Bytes that are not UTF-8, or a body that is not this shape, are `TYPE_MISMATCH`. The program's string is only the message. A stream prints as `stm`. Its type name is `stm`. Dropping the exclusive value with `,` closes the socket. A bare name pushes a borrow, the way a `buf` does. A closed stream is `BOUNDS`. A missing capability is `CAP_DENIED` (kind `sec`) and is checked before the stack is touched.

`~l` writes `name proto port` into the directory `ZOWN_MESH` (or `$TMPDIR/zown-mesh`) and then accepts. `~c` reads that line, waits up to one second, and connects. A name that does not appear is `BOUNDS`. A protocol that differs from the registered one is `TYPE_MISMATCH`. When one program contains both a literal `$name$ $proto$ <port> ~l` and a literal `$name$ $other$ ~c` for the same name, and the protocols differ, the checker reports `TYPE_MISMATCH` before the program runs. A protocol that is not a literal is checked only at run time.

`~o`, `~l`, `~c`, and `~w` use TCP on `[::1]` only. A port outside `1..65535` is `BOUNDS`. A peer that does not answer within one second is `BOUNDS`. `~w` is a loopback relay for one frame in each direction. It is not a path off the machine.

`zown mesh` still exchanges one bundle on UDP. The hello packet now carries that bundle's BLAKE3 from the serving node's id, and the fetcher checks the announcement before it asks for the bytes.

QUIC, a DHT beyond that announcement, NAT traversal, and HTTP/3 are not this slice.

**Protocols are types.** The dense form is the protocol word on `~l` and `~c`, not a second pattern syntax. `??` still matches values. Two peers connect when those words are the same string:

```
`r [ $store$ $get$ 59771 ~l :db ] gr
`t [ $store$ $get$ ~c :db ] gr
```

Content addresses are written `$zown:<hash>$`; mutable refs are
`$zown:<pubkey>$` (latest signed version). `~f` fetch / `~p` publish operate on them.

## 15. Native UI & GPU types — *design-only, except the slice in §25*

> The style-block syntax below is still design-only. The running slice is §25:
> a layout tree, a 5×7 bitmap, pointer and key delivery, one animation tick,
> and a software pipeline whose readback is a `buf`.

UI is **typed data**, not markup (no HTML/CSS; `DESIGN.md` §4). A layout node is a
dense word + a style block + a children block. Style values are **typed** (`Color`
is a `Color`, not a string) so style errors are compile-time `.zerr`s.

```
bx [ layout:[row gap:8 align:center] pad:[16] bg:#1a1a2e ] [
  tx $Hello Zown$ [ size:24 weight:bold color:#fff ]
  bt $Launch$     [ bg:#7c3aed radius:8 role:button hint:$start$ ] :tap [go]
]
```

| Type | Meaning |
|------|---------|
| `LayoutNode` | a node in the UI tree (retained scene graph) |
| `Color` | typed rgba; carries contrast ratio (a11y warnings) |
| `Font` `Spacing` `Transition` | typed style values |
| `GpuBuffer` `GpuPipeline` `RenderPass` | ZownGPU resources |

Responsive layout is a **type constraint** (`row|col@600`), not a media query.
Accessibility (`role`/`label`/`hotkey`/`hint`) and i18n (translation keys, BiDi,
CLDR plurals) are node-type fields, carried in the manifest. Shaders are written in
a **Zown subset**, not GLSL/WGSL.

## 16. Pattern matching — **implemented (M7d, oracle)**

Structural matching over the type system, dispatching in one expression. The form
is `subject [arms] ??`, where `arms` is a block of `[pattern] [body]` pairs. The
first arm whose pattern matches runs, **with the matched subject left on the
stack** for the body to use; if none matches, a structured `NO_MATCH` is raised
(add a default arm). Patterns are *introspected* — `??` reads the pattern's AST,
it never executes it.

```
42 [ [int]   [ , $an int$ . ]      # type pattern: int/big/float/str/block/cap/width/vec
     [str]   [ up . ]              # body sees the subject (here: uppercase it)
     [7]     [ , $seven$ . ]       # literal pattern (int/float/str), compared by value
     [any]   [ , $other$ . ] ] ??  # any is the default arm. There is no bool type
```

| Pattern | Matches |
|---------|---------|
| `[int]` `[big]` … `[vec]` | a value of that type (`type_name`) |
| `[42]` `[$hi$]` | a value equal to the literal (`5 b` matches `[5]`) |
| `[any]` | anything (default). `any` is not a stack word, and `_` is only negate |

Malformed arms (odd count, a non-block arm, or an unrecognized pattern token)
raise `BAD_PATTERN`.

**Destructuring a list — implemented.** A pattern of more than one token matches
a `ls` of that length. Each position is a literal (`[1]`'s `1`, a string), a
type name, `any`, or a **binding name** (any other name). A binding is global
and stays after the arm (SPEC §3); a miss does not bind. One position may be a
block, and that matches a list stored in the list, one level only — a block
inside that is `BAD_PATTERN`. A length or position that does not fit is a miss
(`NO_MATCH` when no later arm matches), not a fault. `ps` accepts a list, and
stores a copy. `cases_v2/match_destructure`. `errors_v2/match_arity`.

### 16.1 Result values — **implemented (M8c-ii, oracle + checker)**

A **result** is the in-language form of a `.zerr`: `ok(value)` or `err(code)`.
It is how "errors are instructions" reaches the program itself, and it is the
concrete form of `DESIGN.md` §2.2's "fallible operations yield `[ok? | data]` and
the data is unreachable until the failure case is consumed" (decision D3: the
consumer is `??`, since `?` is select).

```
[ body ] ty            # run body; ok(its single value) or err(the .zerr code it raised)
```

- `ty` runs the body on an **isolated stack** (like the SIMD constructors) so its
  stack effect is always `( blk -- res )` on both paths — the ok and err shapes
  are identical, which keeps stack programs predictable. Pass inputs through
  bindings (`5 :x [ x 2 / ] at`). The body must leave exactly one value, else
  `BOUNDS`. Output, bindings, and grants the body performed are not undone.
- Any `.zerr` raised inside — including security packets (`CAP_DENIED`) and
  runtime traps (`OVERFLOW`, `UB_TRAP`, `STACK_OVERFLOW`) — becomes `err(code)`.
  A single run may catch at most 8 `STACK_OVERFLOW` faults this way. The next
  one propagates, so a recursion that branches after catching cannot fan out
  (§19).
- **The payload is reachable only through `??`.** `[ok]` matches an ok result and
  runs its body with the *unwrapped value* on the stack; `[err]` matches an err
  result with the *code string*; `[res]` is the ordinary type pattern (no
  unwrap). To every other operator a result is opaque (`TYPE_MISMATCH`); it
  prints as `ok(5)` / `err(DIV_ZERO)`; its truthiness is its ok-ness, so
  `[ … ] ty [then] [else] ? @` branches without exposing the payload.
- **Exhaustiveness is a static rule.** For the literal shape `[ … ] ty [ arms ]
  ??` the checker requires the arms to cover both `ok` and `err` — via
  `[ok]`+`[err]`, `[res]`, or a default `[any]` — else a static `NO_MATCH` and the
  program is rejected before it runs (§8). At run time an unhandled err is
  `NO_MATCH` as well.

```
5 :x 0 :y
[ x y / ] ty [ [ok]  [ 2 * . ]
               [err] [ $div failed: $ \ ct . ] ] ??   # div failed: DIV_ZERO
[ `t rq 1 ] ty ! [ $no net$ . ] [ ] ? @              # probe a capability without faulting
```

Inside a `ty` body a fault is the *intended* err path, so the checker does not
report capability-flow denials there; well-formedness findings (unresolved names,
malformed arms, exhaustiveness) are still reported — no execution makes them right.

## 17. Reserved-symbol allocation (updated)

Part I §5 keeps `( )`, `{ }`, and `#` open. Part II claims:

| Symbol | Now reserved for |
|--------|------------------|
| `` ` `` | capability sigil (§12) |
| `'` | move sigil (§20) — **implemented** |
| `"` | reserved for a future *mutable reference* sigil once heap values exist (§20) |
| `~x` words | `~m` `~n` are lanes (§22). `~p` `~f` are bundles (§24). `~o` `~s` `~r` `~c` `~l` `~w` are `[::1]` streams (§14). Any other `~name` traps `UNSUPPORTED` |
| `» « →` | graph query (§26) — **implemented**. `»` opens a cursor, `→` follows one label, `«` joins the names |
| `??` | pattern-match dispatch (§16). `?` stays select; `??` is not a second meaning of `?` |

Unclaimed symbols remain lex errors so they stay open for future density wins.

## 18. Security diagnostics (`.zerr` extensions)

Security events use the same structured channel as Part I §8, so the AI control
plane and the self-healing loop act on them uniformly. New recovery codes:

`CAP_DENIED`, `AUTH_FAIL`, `INTEGRITY_FAIL`, `SIG_INVALID`, `RATE_LIMITED`,
`UB_TRAP` (an operation whose result would be undefined or unrepresentable —
domain errors, `nan` → integer — trapped at runtime), plus the runtime traps
`OVERFLOW`, `STACK_OVERFLOW`, `NO_MATCH`, `BAD_PATTERN` (§19).

```json
{
  "zerr": "0.2",
  "kind": "sec",
  "code": "CAP_DENIED",
  "msg": "operation requires net-send; not granted",
  "op": "~s",
  "cap": "`t",
  "node": "zown:abc123...",
  "hint": "grant `t in the module manifest, or route via a capability holder"
}
```

## 19. Defined behavior — the no-UB catalogue — **implemented (M8c-iii, oracle)**

**Zown has no undefined behavior.** Every operation that is undefined,
implementation-defined, or a silent footgun in other languages has exactly one
outcome here: a *defined value*, a *structured runtime trap* (a `.zerr`), or a
*static rejection* (`zown check`). Each row has a conformance golden; a native
backend must reproduce the row or fail with `UNSUPPORTED` — never diverge silently.

| Situation | Outcome | Golden |
|-----------|---------|--------|
| `int` result outside `[-2^63, 2^63-1]` (`+ - * _ ab pw fl ce rd n`) | trap `OVERFLOW` | `errors_v2/int_overflow`, `pw_overflow`, `n_overflow` |
| integer literal beyond `int` | lex trap `OVERFLOW` | `errors_v2/lit_overflow` |
| `big` arithmetic | exact, up to 1048576 bits (value) | `cases_v2/big_arith` |
| a `big` result of more than 1048576 bits (`+ - * pw b`), or a digit string longer than 400000 characters given to `b` | trap `BOUNDS` | `errors_v2/big_pw_limit`, `big_mul_limit`, `big_text_limit` |
| width policy result (`wr st ck`) | `int` for widths inside `int` (including `iz`), `big` for `u64 ix ux uz` | `cases_v2/int_checked`, `ptr` |
| division / modulo by zero — int, big, **and float** | trap `DIV_ZERO` | `errors/divzero`, `errors_v2/float_divzero` |
| zero to a negative power | trap `DIV_ZERO` | (unit test) |
| float overflow (`* + pw`) | `±inf` (value) | `cases_v2/float_ieee` |
| `inf - inf` and other IEEE invalid results *from non-finite inputs* | `nan` (value) | `cases_v2/float_ieee` |
| square root of a negative; negative base with fractional exponent | trap `UB_TRAP` (Zown traps where IEEE would create `nan` from *finite* inputs) | `errors_v2/sqrt_negative` |
| `nan` → integer (`fl ce rd`, `b`) | trap `UB_TRAP` | `errors_v2/float_nan_to_int` |
| `±inf` → integer | trap `OVERFLOW` | `errors_v2/float_inf_to_int` |
| whole float beyond `int` | stays a float (`1e+30`) | `cases_v2/float_ieee` |
| `%` with negative operands | result takes the divisor's sign (Python rule), ints and floats | `cases_v2/defined_behavior` |
| string repeat (`rp`) with count ≤ 0 | `""` | `cases_v2/defined_behavior` |
| vector lane index out of range | trap `BOUNDS` | `errors_v2/vec_oob` |
| wrong lane count / `ty` body arity | trap `BOUNDS` | `errors_v2/vec_arity`, `res_arity` |
| stack underflow | trap `STACK_UNDERFLOW` | `errors/underflow` |
| **unbounded recursion** (invocations nested past the limit) | trap `STACK_OVERFLOW` at the invoking site; loops (`;`) never consume depth. `ty` may catch 8 of these per run; the next propagates | `errors_v2/recursion`, `recursion_fan`, `cases_v2/defined_behavior` |
| **block nesting past the parser's limit** | parse trap `REPAIR_SYNTAX` | (unit test) |
| type confusion (`+` on a block, `@` on an int, …) | trap `TYPE_MISMATCH` / `NOT_CALLABLE` | `errors/typemismatch`, `notcallable` |
| unresolved name | **static** `NAME_UNRESOLVED` (rejected before running); runtime trap if reached unchecked | `check/name_unresolved`, `errors/unresolved` |
| capability used without a grant | **static** `CAP_DENIED` when provable; runtime trap `CAP_DENIED` otherwise | `check/flow_*`, `errors_v2/caps_denied*` |
| result not handled exhaustively | **static** `NO_MATCH`; runtime trap `NO_MATCH` | `check/res_exhaustive`, `errors_v2/res_unhandled` |
| null / uninitialized value | **impossible** — no null exists; a name is bound or `NAME_UNRESOLVED` | — |
| use-after-free, out-of-bounds memory, data race | **impossible in this model** — no raw memory (§21). Lanes share one stack and move values only through the pipe (§22), so a tick cannot race itself | §21, §22 |
| lane pipe holds 8 values, or a pull from an empty pipe | trap `BOUNDS` | `errors_v2/pipe_full`, `pipe_empty` |
| `\|` outside a running lane | trap `TYPE_MISMATCH` | `errors_v2/pipe_outside` |
| `rn` while a tick is already running | trap `TYPE_MISMATCH` | `errors_v2/tick_reenter` |
| `lc` or `rn` given a negative int | trap `BOUNDS` | `errors_v2/lane_negative` (`rn` is the same rule) |
| `~` name other than `~m` `~n` `~p` `~f` `~o` `~s` `~r` `~c` `~l` `~w` | trap `UNSUPPORTED` | `errors_v2/lane_unknown` |
| `~s` `~r` `~o` `~c` `~l` `~w` without its capability | trap `CAP_DENIED` (kind `sec`) | `errors_v2/stream_send`, `stream_recv`, `stream_open` |
| `~o` to a host other than `::1` | trap `BOUNDS` | `errors_v2/stream_host` |
| `~c` when the name was not registered | trap `BOUNDS` | `errors_v2/stream_miss` |
| `~c` protocol differs from the listener's | trap `TYPE_MISMATCH`, also static when both are literals | `check/stream_proto` |
| a queued compute job skips a real-time lane | **impossible** — each tick runs every registered lane, then at most one job | `cases_v2/lanes` |
| `ts` / `pp` body leaves a false value | trap `TEST_FAIL` | `errors_v2/test_fail` |
| a graph name that is empty or contains whitespace | trap `TYPE_MISMATCH` | (unit test) |
| `so` on a bundle whose BLAKE3 trailer does not match the bytes | trap `INTEGRITY_FAIL` (kind `sec`) | `errors_v2/bundle_bad` |
| `so` on a well-formed Ed25519 trailer that does not verify | trap `SIG_INVALID` (kind `sec`) | `errors_v2/signed_bad` |
| `so` on an inclusion proof that does not match this VM's log | trap `INTEGRITY_FAIL` (kind `sec`) | `errors_v2/include_bad` |
| `lp` when this bundle's digest is not in the log | trap `BOUNDS` | `errors_v2/proof_absent` |
| `so` on text that is not a `zown-sync` bundle | trap `TYPE_MISMATCH` | (unit test) |
| `se` when no span is open | trap `TYPE_MISMATCH` | `errors_v2/span_empty` |
| `ch` given a string that is not 64 hex digits | trap `TYPE_MISMATCH` | (unit test) |
| `hd` on an empty string | trap `BOUNDS` | `errors_v2/head_empty` |
| `bf` length above 1048576 | trap `BOUNDS` | (unit test) |
| `bf` given a negative int | trap `TYPE_MISMATCH` | (unit test) |
| `bg` / `bp` index outside the buffer | trap `BOUNDS` | `errors_v2/buf_oob` |
| `bp` on a borrow | trap `TYPE_MISMATCH` | `errors_v2/buf_borrow` |
| `bg` or `ln` after the exclusive buf was dropped | trap `BOUNDS` | `errors_v2/buf_freed` |
| `fr` / `fw` / `mm` / `mo` / `ml` / `en` / `tm` without the capability, or a path outside the `gd` root | trap `CAP_DENIED` (kind `sec`). Also static when the checker can prove it | `errors_v2/io_denied`, `io_escape`, `map_denied`, `env_denied`, `clock_denied`; `check/io_denied` |
| `mo` / `ml` on a file that is not a snapshot | trap `INTEGRITY_FAIL` (kind `sec`) | `errors_v2/map_short`, `map_load` |
| `fr` of a missing file, or a file larger than 1048576 bytes | trap `BOUNDS` | `errors_v2/io_missing` (missing). The size limit is a unit test |
| `ag` index outside `0 .. ac` | trap `BOUNDS` | `errors_v2/arg_oob` |
| `en` of a name that is not set | trap `BOUNDS` | `errors_v2/env_unset` |
| `ad` tag does not match | trap `INTEGRITY_FAIL` (kind `sec`) | `errors_v2/crypt_tag` |
| `ev` signature does not verify | trap `SIG_INVALID` (kind `sec`) | `errors_v2/crypt_sig` |
| `sw` signature does not verify | trap `SIG_INVALID` (kind `sec`). The old word stays | `cases_v2/swap` |
| `sw` test does not leave one truthy value | the test's trap (`TEST_FAIL` or `BOUNDS`). The old word stays | `cases_v2/swap` |
| `sw` name was not registered with `wd` | trap `BOUNDS` | `errors_v2/swap_miss` |
| `nt` given a string with a newline | trap `TYPE_MISMATCH` | (unit test) |
| `ts` / `pp` body leaves a number of values other than one | trap `BOUNDS` | (unit test) |
| `gp` shader leaves anything but one color | trap `TYPE_MISMATCH`. No buffer is pushed | `errors_v2/shader` |
| `gp` width or height below 1, or a picture above the buffer budget | trap `BOUNDS` | (unit test) |
| `an` tick count below 0 | trap `BOUNDS` | (unit test) |
| `an` width does not fit `int` | trap `OVERFLOW` | (unit test) |
| `dc` or `cx` arithmetic outside `int`, or a decimal scale above 18 | trap `OVERFLOW` | `errors_v2/dec_overflow`, `cx_overflow` |
| `iz` value outside the signed pointer range | trap `OVERFLOW` | `errors_v2/iz_overflow` |
| list index outside the collection, or `po` on an empty list | trap `BOUNDS` | `errors_v2/list_oob` |
| `ps` on a borrowed collection | trap `TYPE_MISMATCH` | `errors_v2/list_borrow` |
| `pk` or `ky` on a value that is not a node | trap `TYPE_MISMATCH` | (unit test) |
| a pointer or key misses, or the button has no handler | the event is dropped | `cases_v2/click` |
| resource exhaustion (a non-terminating loop, recursion depth) | *implementation-defined limits*; not UB (the runtime may trap or keep running). A `big` too large is **not** in this row: it is the `BOUNDS` row above | — |
| empty `av` or `ve` buf | trap `BOUNDS` | `errors_v2/av_empty`, `ve_empty` |
| `av` of an OBU whose size runs past the buffer | trap `INTEGRITY_FAIL` (kind `run`) | `errors_v2/av_trunc` |
| `ve` of a buf that is not 384 bytes | trap `UNSUPPORTED` | `errors_v2/ve_size` |
| `ve` then `av` of the 16×16 fixture | the I420 BLAKE3 | `cases_v2/av1` |
| empty `op` buf | trap `BOUNDS` | `errors_v2/op_empty` |
| `op` of a TOC other than config 18 mono code 0 | trap `UNSUPPORTED` | `errors_v2/op_toc` |
| `op` of a config-18 packet with no payload | trap `INTEGRITY_FAIL` (kind `run`) | `errors_v2/op_short` |
| `op` of the checked-in narrowband packet | the PCM BLAKE3 | `cases_v2/opus` |
| empty `oe` buf | trap `BOUNDS` | `errors_v2/oe_empty` |
| `oe` of a buf that is not 960 bytes | trap `UNSUPPORTED` | `errors_v2/oe_size` |
| `oe` then `op` of the golden PCM | the PCM BLAKE3 | `cases_v2/opus_enc` |

Every trap above is a value when it happens inside `ty` (§16.1):
`[ f @ ] :f [ f @ ] ty` yields `err(STACK_OVERFLOW)`. The oracle's limits are
128 nested invocations, 8 caught depth traps per run, and 256 nested blocks.
The 9th caught depth trap propagates (`errors_v2/recursion_fan`). Native
runtimes set their own numbers but the *kind* of outcome is fixed by this table.

## 20. Ownership — linear bindings — **implemented (M8c-iv, oracle + checker)**

`DESIGN.md` §2.2 asks for move/borrow tokens. In a stack language most of that
discipline already exists: **pop is a move, dup/over is a borrow**, and values on
the stack have exactly one owner. Only *bindings* can hold a value indefinitely,
so ownership needs exactly one token (decision D4, 2026-09-07; `!` and `&`
remain logical-not and over):

| Form | Meaning |
|------|---------|
| `name`  | **borrow** — push a copy; the binding stays live (Part I §3, unchanged) |
| `'name` | **move** — push the value and **unbind** `name`; the value now has one owner: the stack |

```
5 :x  x x + .      # 10  borrows
'x .               # 5   moved out — x is unbound from here on
x                  # NAME_UNRESOLVED (static and run time)
7 :x  x .          # 7   rebinding makes it live again
[ 1 2 + ] :f 'f @  # a block moves out and runs; f is gone
```

- A move of a name with no live binding is `NAME_UNRESOLVED` (op `'name`).
  Builtins are not bindings and cannot be moved; after `'s`, a bare `s` falls
  back to the builtin `to_str` exactly as if the binding had never existed.
- **Static use-after-move.** Within one node sequence the checker (§8) tracks
  names moved so far: a later bare `name` (unless it is also a builtin) or a
  second `'name` is a static `NAME_UNRESOLVED` and the program is rejected.
  A `:name` clears the mark; any node that can run code (`@ ; ??`, `gr`, `ty`,
  SIMD constructors) clears all marks, since it may have rebound anything.
  Blocks that run immediately at their position (`@`, the `;` condition, the
  `? @` branches, `??` bodies, `gr`, `ty`, constructors) inherit the marks; the
  `;` body (its condition ran first) and escaped blocks start clean. Inside `ty`
  the fault is the handled path and is not reported. Goldens: `conformance/check/
  move_*`.
- **Why it matters later.** Today every value is immutable, so a move is only a
  rebinding discipline. When the M9 memory model introduces heap values (`buf`,
  fat pointers), `'name` is the transfer of *exclusive* ownership the drop/no-GC
  story needs, and `"` is reserved for the mutable-reference sigil that story
  will add. The rule is fixed now so the checker's flow analysis is already in
  place when memory arrives. The heap those moves will own is specified in §21
  and is not implemented: the oracle does not allocate a `buf`.

### Secret values — **implemented**

`v sy` wraps `v`. `.`, `pr`, `s`, and the six comparisons refuse it with
`TYPE_MISMATCH` and do not show the inner value. `=` duplicates the wrapper.
`,` drops it. `[secret]` matches it. A result that contains a secret is refused
the same way. The checker rejects `sy` immediately followed by one of those
words, outside `ty`. WASM refuses `sy`.

## 21. Memory — fat pointers (`buf`) — **implemented (M18, oracle + Rust VM)**

A `buf` is the only reference to heap memory. It is a fat pointer: a base the
program cannot observe, a byte length, and a permission. There is no integer
address, no null, and no way to forge one. An index outside `0 .. length`, or
a use after the exclusive owner has been dropped, is `BOUNDS`. It is never a
raw load. The runtime grants at most 1048576 bytes per `bf`. A larger request
is `BOUNDS`. mmap and sharing across processes are not this value.

| Word | Effect |
|------|--------|
| `bf` | `n bf` allocates `n` zero bytes and pushes an **exclusive** `buf`. `n` is an `int` `≥ 0`, else `TYPE_MISMATCH`. A length the runtime will not grant is `BOUNDS` (an implementation-defined budget, not UB). |
| `ln` | `buf ln` pushes the byte length. `ln` keeps its one meaning, length, and also accepts a string, a block, or a collection. |
| `bg` | `buf idx bg` pushes the byte at `idx` as an `int` in `0..255`. |
| `bp` | `buf idx byte bp` stores `byte` (`int`) at `idx`. |

`bg` and `bp` are three characters or fewer and do not reuse `at` (vector
index), `st` (saturate), or `b` (big).

Stack effects: `n bf` pushes the buf. `buf idx bg` leaves the buf and pushes the byte. `buf idx byte bp` leaves the buf. `buf ln` consumes the buf and pushes the length, the same shape as `ln` on a string. Consuming the exclusive value (`ln`, `.`, `pr`, `s`, or `,`) frees the bytes. `bg` and `bp` do not consume it, so the owner can keep writing.

A bare name of an exclusive binding pushes a borrow. The binding stays exclusive. `=` on a buf pushes a borrow and leaves the original value under it. `'name` moves the value as it is: an exclusive stays exclusive, and the bytes are not freed by the move.

It prints as `bf(n)` when exclusive and `bf&(n)` when borrowed. A freed buffer prints as `bf(-)` or `bf&(-)`. The number in parentheses is the length, never an address. The type name for `??` is `buf`. A buf is truthy when its length is greater than 0.

**Ownership.** Allocation is exclusive.

- `=` on a `buf` pushes a **borrow** and leaves the exclusive value under it.
  A borrow may `bg` and `ln`. It may not `bp` (`TYPE_MISMATCH`).
- `,` on an exclusive `buf` frees the bytes, then drops the value. `,` on a
  borrow drops only the borrow.
- `'name` moves whatever the binding held. Exclusive stays exclusive. The
  bytes are freed only when that exclusive value is dropped.
- A borrow whose exclusive owner has already been dropped is dangling. `bg`
  and `ln` on it are `BOUNDS`. `bp` on any borrow is `TYPE_MISMATCH`. The fat
  pointer does not become an address the program can reuse.

`"` stays reserved for a future mutable reference that is not exclusive
ownership (§17, §20). It is not a word.

### Collections — **implemented (M28, oracle + Rust VM)**

A collection is a fat pointer with the same ownership as a `buf`. It is not a block, and it is not a `buf` the program can `bg`. The element budget is 1048576, the same limit as `bf`. Elements are an `int` or a string with no newline. A map key, a tree key, and a trie key are one word: a non-empty string with no whitespace. `=` and a bare name push a borrow. `ps`, `po`, and `pt` need the exclusive value. A borrow is `TYPE_MISMATCH`. A use after the exclusive owner was dropped is `BOUNDS`.

| Word | Stack | Result |
|------|--------|--------|
| `ls` | `ls` | an empty list. `ps` appends, `po` pops the last, `gt` indexes from 0 |
| `mp` | `mp` | an empty map. `key val pt` inserts. `key gt` reads. A missing key is `BOUNDS`. Scan order is insertion order |
| `sc` | `sc` | an empty set. `ps` adds. `hs` pushes 1 or 0. Scan order is ints, then strings |
| `qu` | `qu` | an empty queue. `ps` enqueues, `po` dequeues the front |
| `rg` | `n rg` | a ring of capacity `n` (`n` ≥ 1). A push past capacity drops the oldest |
| `te` | `te` | an empty B-tree of minimum degree 2. `key val pt` inserts. Scan order is sorted by key |
| `ti` | `ti` | an empty character trie. `key pt` inserts. `prefix px` pushes the keys with that prefix. An empty prefix lists every key |
| `bm` | `n bm` | a bloom filter of `n` bits, one hash. `ps` sets the bit. `hs` reads it |
| `pq` | `pq` | an empty min-heap of ints. Equal values pop in insertion order |
| `bv` | `n bv` | `n` zero bits. `idx gt` reads a bit. `idx bit pt` writes 0 or 1 |
| `sk` | `coll sk` | the canonical text, and the collection stays. A bloom filter has no scan |
| `ln` | `coll ln` | the element count, or the bit length for `bm` and `bv`. Consuming the exclusive value frees it |

An empty pop, an index outside the collection, a missing map or tree key, a ring or bit count below 1, and a bit that is not 0 or 1 are `BOUNDS`. `gt` is not `at`. None of these words is `bf`.

The list, queue, and ring scan is one element per line. A map or tree scan is `key value` on each line. A set scan is one element per line. A trie scan is one key per line, in lexicographic order. A priority queue scan is the pop order, and it does not remove the values. A bit vector scan is a string of `0` and `1`, index 0 on the left. An empty scan is `""`.

The bloom hash is FNV-1a, 32 bits, one bit: start at 2166136261, then for each UTF-8 byte `h = (h xor byte) * 16777619` modulo 2^32. The bit is `h` modulo `n`.

A collection prints as `ls(n)` when exclusive and `ls&(n)` when borrowed. A freed one prints `ls(-)`. The other kinds use their own word in place of `ls`. The number is the element count, or the bit length for `bm` and `bv`. The type name for `??` is that word. It is truthy when the count is greater than 0.

## 22. Concurrency — fast lanes — **implemented (M10, oracle + Rust VM)**

`~`, `^`, and `|` schedule work. The oracle does not start an OS real-time
thread. It runs a cooperative tick scheduler, and the Rust VM, including a
program compiled with `zownc native`, follows the same steps. A later host that
pins OS threads must not change the trace this section defines.

Lanes and jobs share the one operand stack. A body in the conformance programs
is stack-neutral aside from the pipe. The scheduler does not preempt: a slice
runs until its block returns, and `rn` from inside a slice is `TYPE_MISMATCH`.

### Topology

`hw` pushes the CPU count. `ZOWN_CPUS`, when it is an integer ≥ 1, replaces the
host count so a test can pin the topology. An empty or non-numeric value is
ignored.

`room = max(cpus - 1, 1)`. One CPU stays a worker when the machine has more than
one; a single CPU still offers one real-time slot.

`n lc` sets the requested slot count and pushes the grant `min(n, room)`. `n`
is a plain `int`. A non-int is `TYPE_MISMATCH`. A negative int is `BOUNDS`.
Calling `lc` again rebalances before the next compute slice. Until the first
`lc`, the request is the default `min(2, room)`.

Workers = `max(cpus - granted, 1)`. Granted slots are not also workers.

`zown tune` prints `cpus`, `granted`, `workers`, and `pinned` when the grant is
at least one, otherwise `fibers`. `zown tune N` uses N as the request. It calls
the same function the VM uses.

### Registering work

| Token | Effect |
|-------|--------|
| `~m` | pop a block and register it as the input lane. A non-block is `NOT_CALLABLE` |
| `~n` | the same, for the net lane |
| `^` | pop a block onto worker 0's deque. A non-block is `NOT_CALLABLE` |
| `\|` | pop a value into the running lane's pipe. Outside a lane this is `TYPE_MISMATCH` |
| `pm` | pull one value from the input pipe (FIFO) |
| `pn` | pull one value from the net pipe |

`|` is send only. `pm` and `pn` are the pulls, so the pipe operator does not
also mean receive. The pipe holds 8 values. A send into a full pipe, or a pull
from an empty one, is `BOUNDS`.

`~` must be followed by a name or the lexer raises `REPAIR_SYNTAX`. `~m` and
`~n` are the lanes. The other implemented names are the streams and the
bundle words in §14. Any name outside that set is `UNSUPPORTED`. The checker
treats a block consumed by `~m`, `~n`, or `^` as escaped: those operators are
not inline invocations like `gr` or `ty`.

### Ticks

`k rn` runs k ticks. `k` is a plain `int` ≥ 0, with the same type and bounds
rules as `lc`. The trace (`sg` pushes it) accumulates across `rn` calls. `ws`
pushes the steal count. Neither is reset by a later `rn`.

Each tick, in order:

1. The registered lanes, input then net. The first `granted` of those are the
   pinned class; the rest run as fibers. Both classes run once, pinned first.
   A lane with no body is skipped and does not take a slot.
2. At most one compute job. The worker is `rr` modulo the worker count. `rr`
   starts at 0 and increases by one each tick, including a tick with no job.
   That worker pops from the left of its deque. If the deque is empty, the
   scheduler scans the following workers and pops from the right of the first
   non-empty deque, and that pop counts as one steal. No job means no `c`.

The trace is one letter per slice that actually ran: `m`, `n`, then `c` when a
job ran. A job queued by a lane is visible to the compute slice of that same
tick. An `lc` in a lane updates the worker count before that slice; the lane
list for the tick was chosen at the start of the tick.

A queued job cannot skip a lane. Every tick spends its compute budget on one
job after every registered lane has run. That is the real-time property this
runtime can show. Wall-clock priority and `SCHED_FIFO` are not part of the
observable behavior.

### What a backend must match

WASM does not emit `|`, `^`, or `~name`. It refuses them at compile time. A
native backend that runs the program must reproduce the trace and the traps in
§19. Two hosts may report different `hw` values; a conformance program that
needs a stable trace calls `1 lc`, which grants one slot on every machine.

## 23. Batteries — **implemented for host I/O (M20)**; crypto is still design-only

M11 ships the std words in §7 (`mx`, `mn`, `cl`), `zown test`, and `zown fmt`.
M20 ships host I/O. Crypto stays named here and is not implemented. A stub that
hashed with a stand-in would be a lie.

| Area | Frozen choice | Word |
|------|----------------|------|
| Hash | BLAKE3 | `h3` — **implemented** (§24). The digest is 64 hex digits, not a separate value type yet |
| Symmetric box | ChaCha20-Poly1305 | `ae` seals, `ad` opens. **Implemented** below |
| Signature | Ed25519 | `es` signs, `ev` verifies. **Implemented** below |
| Key agreement | X25519 | `xk`. **Implemented** below |
| Files | `` `d ``, path-scoped | `gd` `fr` `fw` — **implemented** below |
| Clock | `` `c `` | `tm` — **implemented** below |
| Arguments | the program vector | `ac` `ag` — **implemented** below. Not a capability |
| Env | `` `v ``, one name | `en` — **implemented** below |

### Host I/O — **implemented (M20, oracle + Rust VM)**

The program does not start with a view of the disk, the environment, or the clock. `` `d [body] gr `` grants the disk capability and does not grant a path. File words still refuse until a root is live.

| Word | Stack | Result |
|------|--------|--------|
| `gd` | `path [body] gd` | run `body` with `` `d `` granted and `path` as a root, then restore both |
| `fr` | `path fr` | an exclusive `buf` of that file's bytes |
| `fw` | `buf path fw` | write every byte. The `buf` stays. A borrow may be the source |
| `ac` | `ac` | how many program arguments the host passed |
| `ag` | `idx ag` | that argument. An index outside `0 .. ac` is `BOUNDS` |
| `en` | `name en` | the value of that variable. Needs `` `v ``. An unset name is `BOUNDS` |
| `tm` | `tm` | push the monotonic tick, then wall unix seconds. Needs `` `c `` |
| `rx` | `n rx` | push an exclusive buf of `n` random bytes. Needs `` `x ``. `ZOWN_RNG_SEED` pins a xorshift64* stream; otherwise the OS CSPRNG. A negative length is `TYPE_MISMATCH`. Above 1048576 is `BOUNDS` |
| `ae` | `key nonce plain aad ae` | ChaCha20-Poly1305 seal: ciphertext with the 16-byte tag appended |
| `ad` | `key nonce boxed aad ad` | open that seal. A bad tag is `INTEGRITY_FAIL` |
| `es` | `seed message es` | Ed25519 signature, 64 bytes |
| `ev` | `public message sig ev` | push `1` when the signature matches. Otherwise `SIG_INVALID` |
| `xk` | `scalar point xk` | X25519 shared secret, 32 bytes |

A path is a string. The separator is `/`. A relative path starts at the process working directory. The check walks the path: `.` is skipped, `..` pops a component, and a symlink is followed, up to 40 links. The candidate that remains must equal a live root, or sit inside a root that is not an existing file (`root/` is the prefix, so a grant of `/tmp/zown` does not cover `/tmp/zown2`). A symlink that resolves outside the root is `CAP_DENIED`. An existing-file root allows only that file.

`fr` of a directory is `TYPE_MISMATCH`. A missing file is `BOUNDS`. A file larger than 1048576 bytes is `BOUNDS`, the same budget as `bf`. `fw` creates or truncates the file. It does not create a missing parent directory; that refusal is `BOUNDS`. A freed `buf` is `BOUNDS`. An empty path or a NUL in a path or a variable name is `TYPE_MISMATCH`.

`ac` and `ag` read the vector the host passed after `--` (`zown run file.zn -- a b`). They do not read the toolchain's own argv, so `zown run` and `zownc run` agree when no words follow `--`. The default vector is empty.

`en` looks up one name. It does not list the environment. `` `v `` is the capability.

`tm` pushes two ints. `ZOWN_TICK`, when it is an integer that fits `int`, replaces the monotonic reading. `ZOWN_WALL` does the same for the wall clock. Anything else in those variables is ignored and the host clock is used. The conformance runners set `ZOWN_TICK=1` and `ZOWN_WALL=0`, and `cases_v2/clock` prints `0` then `1`. An unpinned monotonic reading is host-specific and is not a golden.

There is no subprocess word, no signal word, no socket word, and no delete word. Those stay out of this slice.

`ae` consumes its four values and pushes one exclusive `buf`. `ad` does the same with the seal in place of the plaintext. `es` consumes the seed and the message. `ev` consumes the public key, the message, and the signature. `xk` consumes the scalar and the point. A bare name passes a borrow, so a binding keeps its exclusive `buf`. A freed `buf` is `BOUNDS`.

The key is 32 bytes and the nonce is 12. The seed, the public key, the scalar, and the point are 32 bytes. The signature is 64. Any other length is `TYPE_MISMATCH`. The seal is the ciphertext followed by the tag. A seal shorter than 16 bytes is `TYPE_MISMATCH`. Plaintext and associated data may be empty. A seal longer than 1048576 bytes is `BOUNDS`.

This is RFC 8439 for the seal, RFC 8032 for the signature, and RFC 7748 for the exchange. `cases_v2/crypt` runs those three test vectors. The arithmetic is not constant-time. There is no second hash, no certificate, and no TLS. `h3` stays BLAKE3. `ni` stays the BLAKE3 node id; an Ed25519 public key is a `buf` the program holds.

Collections are the fat pointers in §21. A block stays code. `zown lsp`,
`zown doc`, and `zown pkg` are the M30 commands in §9. A mesh REPL is still
not a command.

`zown fmt` rewrites whitespace only: one space between tokens, source line
breaks kept, blank lines removed, a trailing newline. It is idempotent.
`zown test [path]` runs `*.zn` files (default `tests/zn`). A sibling `.out` is
the stdout golden, a sibling `.code` is the recovery code, and a file with
neither passes when it runs without a trap. The runner is ungated, like the
conformance oracle.

### Media — **AV1 still (M31 decode, M33 encode)**

`av` pops one buf and pushes an exclusive buf of 8-bit I420, Y then U then V. The input is a raw OBU sequence: a temporal delimiter, a profile-0 reduced still sequence header, and one frame. Empty is `BOUNDS`. A declared size past the buffer, or a tile the range coder cannot finish, is `INTEGRITY_FAIL` with kind `run`. Another profile, a frame larger than 64 pixels, CDEF, restoration, film grain, and a non-square partition are `UNSUPPORTED`.

`ve` pops one buf of 16×16 4:2:0 I420 (384 bytes) and pushes an exclusive buf of a raw OBU sequence. The frame is lossless: qindex 0 and a 4×4 Walsh-Hadamard. `av` of that buf is the same 384 bytes. Empty is `BOUNDS`. Any other length is `UNSUPPORTED`. A second profile is not encoded.

`cases_v2/av1` encodes the pixels of the checked-in still and decodes them. The printed line is BLAKE3 of those pixels.

`op` pops one buf and pushes an exclusive buf of 960 bytes, s16le, mono, 48 kHz. The only packet is TOC config 18, mono, code 0 (a 10 ms narrowband CELT frame). Empty is `BOUNDS`. Another TOC is `UNSUPPORTED`. A payload the range coder cannot finish is `INTEGRITY_FAIL` with kind `run`. `cases_v2/opus` prints BLAKE3 of that PCM.

`oe` pops 960 bytes of that PCM and pushes an exclusive buf of one such packet. `op` of that packet is the same PCM. Empty is `BOUNDS`. Any other length is `UNSUPPORTED`. A frame the transient narrowband codebook cannot reconstruct is `UNSUPPORTED`. `cases_v2/opus_enc` encodes the golden PCM and decodes it.

## 24. ZownNet — the slice that runs — **implemented (M12, oracle + Rust VM)**

A bundle is a string. Its address is `h3`: BLAKE3 of the UTF-8 bytes, written
as 64 lowercase hex digits. `~p` stores the string under that address and
pushes the address. `~f` pops an address and pushes the string. A non-string,
or a hash that is not 64 hex digits, is `TYPE_MISMATCH`. An address with no
bundle is `BOUNDS`. The store is local to the VM. A golden can publish and
fetch without a socket (`cases_v2/bundle`).

`ni` pushes this VM's node id, 64 hex digits. `ZOWN_NODE`, when set and
non-empty, is hashed with BLAKE3 to make that id; otherwise the id is 32
random bytes. `ua` pushes the IPv6 unique-local form: the first byte is
`0xfd` and the next 15 bytes are the start of the node id, printed as eight
groups of four hex digits. This id is **not** an Ed25519 key. Signing and key agreement are the `buf`
words in §23. They do not replace `ni`.

`zown mesh [port]` runs two peers. Each is an IPv6 UDP socket. They rendezvous
at `[::1]:port` (default 59770): one binds it, the other announces, then fetches
the bundle `hello bundle` by its BLAKE3 address and checks the hash. The same
announce is offered to `ff02::5a77` on that port. A host that cannot deliver
the group still completes the exchange on `[::1]`, which does not leave the
machine. The hello packet carries the bundle hash from the serving node
id, and the fetcher checks that announcement before it requests the bytes.
QUIC and a DHT are not this command. Streams on `[::1]` are §14.

## 25. Layout — **implemented (M13 layout, M27 glyphs, input, tick, readback; oracle + Rust VM)**

UI is data. There is no markup. A program builds a tree and `ly` pushes its
geometry. `zown draw` paints that tree as a PPM. Boxes are rectangles. Text
and button labels are a 5×7 bitmap. `gp` is a software pipeline: the test
reads the rectangle back from a `buf`. A hardware device, audio, and a PDF
exporter stay design-only (§15).

| Word | Stack | Result |
|------|--------|--------|
| `co` | `r g b co` | a color. Each channel is a plain `int` in `0..255`, else `BOUNDS` |
| `tx` | `$text$ size color tx` | a text node. `size` is an `int` ≥ 1. Width is the number of characters times `size`; height is `size`. A newline in the text is `TYPE_MISMATCH` |
| `bt` | `$label$ size color bt` | a button. Width is the text width plus `size` on each side; height is `size * 2`. The accessible name is the label. It has no handler |
| `bh` | `$label$ size color [body] bh` | the same button, plus a handler. `ly` still prints `bt` |
| `pk` | `node x y pk` | run the deepest button whose rectangle contains the point. The handler runs on the caller's stack |
| `ky` | `node $key$ ky` | run the first button, in child-before-self order, whose label equals `key` |
| `an` | `node n an` | add `n` to the node's width and push the same node. `n` is a tick count, an `int` ≥ 0 |
| `gp` | `w h [shader] gp` | an exclusive `buf` of a `w` by `h` rectangle in the shader's color |
| `rw` | `color gap pad [nodes] rw` | a row. The block runs on a fresh stack and must leave nodes |
| `cm` | `color gap pad [nodes] cm` | a column, same rule |
| `ly` | `node ly` | the dump below, one string |

`pad` and `gap` are plain `int`s ≥ 0, else `BOUNDS`. A child that is not a node is `TYPE_MISMATCH`. Children are start-aligned: a column stacks them downward, a row lays them to the right, separated by `gap`, inset by `pad`. An empty box is `pad*2` by `pad*2`.

`ly` walks preorder. A box line is `rw|cm x y w h`. A leaf line is `tx|bt x y w h ok|low text`. Indentation is two spaces per level. Coordinates are the top-left of the root passed to `ly`, not a stored origin. `ok` means the leaf's color against its parent box (or black, if it is the root) passes the contrast test; `low` means it does not. Luma is linear Rec. 709, `(2126*r + 7152*g + 722*b) // 1000`. It passes when `(hi+128)*10 >= (lo+128)*45`.

`zown draw file.zn` runs the program and paints the one node it leaves. The root must have area. The file is a binary `P6` PPM. A box fills its rectangle with its color, then children paint over it. A `tx` node paints only glyph pixels, in its own color, so the parent shows through the holes. A `bt` node fills its rectangle, then paints the label. The label's cell size is half the button height. Its origin is `(x + height/2, y + height/4)`. Ink is black when the button's luma is at least 1280, and white otherwise.

The glyph is 5 columns by 7 rows. Bit 4 of a row is the left column. A pixel at local `(x, y)` in a cell of the node's `size` reads column `x * 5 // size` and row `y * 7 // size`. A code point with no glyph is blank. The oracle's table covers space, `H`, `i`, `G`, and `o`, which is enough for the word `Hi` and the label `Go`.

A point hits a button when `x0 ≤ x < x0+w` and `y0 ≤ y < y0+h`, using the same origins as `ly`. Children are tested first, so the deepest button wins. A button with no handler still consumes the hit: a later sibling does not run. A miss is dropped. `ky` uses the same walk and compares the label. A newline in the key is `TYPE_MISMATCH`. Both words pop the node.

`an` mutates the node a dup or a bare name already shares, then pushes it. `n < 0` is `BOUNDS`. A width that does not fit `int` is `OVERFLOW`. The count is one tick in the sense of §23: N ticks add N to the width. `ly` after `an` shows the new width.

`gp` checks `w` and `h` before the shader runs. Each is an `int` ≥ 1, else `BOUNDS`. `w * h` above `1048576 // 3` is `BOUNDS`, the same budget as `bf`. The shader runs on a fresh stack with the authority of the caller (the checker walks it inline, as it walks `rw`). It must leave exactly one color. Anything else is `TYPE_MISMATCH` and the word pushes nothing. The buffer is row-major RGB, three bytes per pixel, every pixel that color. The bytes match the PPM body of a solid box of the same size and color. A shader that faults keeps its own `.zerr`.

`bh`'s handler is an escaped block: it does not inherit the caller's capability marks. `pk` and `ky` run it later, on the caller's stack.

## 26. The graph — **implemented (M14 bundle, M24 signature and log; oracle + Rust VM)**

The store that runs is an in-memory graph, a text bundle, a snapshot file a `buf` can reopen, a column table, and a set-union merge. Vertices, edges, column names, and cells are single words: no whitespace, not empty. A duplicate vertex, edge, or column is a no-op and does not move the one that is already there. Insertion order is the order a snapshot writes, until `mg` sorts the union. A signed patch of the graph stays design-only (`DESIGN.md` §7). Replacing one running word is §27.

| Word or op | Stack | Result |
|------------|--------|--------|
| `gv` | `name gv` | ensure a vertex. Pushes nothing |
| `ge` | `src label dst ge` | ensure the edge `src -label→ dst`, and both vertices |
| `gs` | `gs` | push the snapshot text |
| `gl` | `snapshot gl` | replace the graph with that snapshot |
| `gh` | `gh` | push BLAKE3 of the snapshot's UTF-8, 64 lowercase hex digits |
| `»` | `name »` | push a cursor. It holds `name` if that vertex exists, else it is empty. A missing name is not an error |
| `→` | `cursor label →` | follow `label` from each name in the cursor. Edge order is insertion order. A destination is kept once, the first time it is seen |
| `«` | `cursor «` | pop the cursor and push its names joined by one space. An empty cursor pushes `""` |
| `sb` | `sb` | push the sealed bundle |
| `sl` | `seed sl` | push that bundle plus an Ed25519 trailer. `seed` is a 32-byte `buf` |
| `so` | `bundle so` | check the seal, replace the graph, push the new `gh` |
| `la` | `la` | append this bundle's digest to the transparency log and push the new size |
| `lp` | `lp` | push one `include` line for this bundle. `BOUNDS` when it is not in the log |
| `lr` | `lr` | push the log root, 64 hex digits. An empty log pushes `""` |
| `mm` | `path mm` | fsync the snapshot at `path`. Needs `` `d `` and a `gd` root |
| `mo` | `path mo` | exclusive `buf` of that file, when it is a snapshot. Needs `` `d `` |
| `ml` | `path ml` | replace the graph from that file. Needs `` `d `` |
| `tc` | `name tc` | ensure a column. A duplicate name stays where it is |
| `tu` | `cell cell tu` | append one row. One single-word cell per column, in column order |
| `tq` | `name tq` | push that column, cells separated by newlines. Empty is `""` |
| `mg` | `snapshot mg` | union that snapshot into the graph. Both edges stay. The result is sorted |

A name that is not a string, or a string that is empty or contains whitespace, is `TYPE_MISMATCH`. `→` and `«` on a value that is not a cursor are `TYPE_MISMATCH`. The cursor's type name is `cur`. It is truthy when it holds at least one name. It prints as `cur(n)`, where `n` is how many names it holds.

The snapshot is one line per vertex, then one line per edge, in insertion order:

```
v a
v b
e a knows b
```

Each line ends with `\n`. An empty graph is the empty string. `gh` of that empty graph is BLAKE3 of zero bytes: `af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262`.

The bundle is the snapshot with a header and trailers. The header is the line `zown-sync 1`. The first trailer is the line `blake3` plus the BLAKE3 of every byte before it, including the newline that ends the body. Two more trailers may follow, in this order: an `ed25519` line, then an `include` line. A BLAKE3-only bundle is still a bundle.

```
zown-sync 1
v a
blake3 <64 hex digits>
ed25519 <64 hex public key> <128 hex signature>
include <index> <size> <64 hex sibling>...
```

`so` finds the last line that starts with `blake3 `, hashes the bytes before that line, and compares. A trailer that is not 64 hex digits, a missing header, a trailer in the wrong order, or a snapshot line the parser cannot read is `TYPE_MISMATCH`. A hash that does not match the bytes is `INTEGRITY_FAIL` with kind `sec`. The graph is left unchanged.

The `ed25519` line is a signature of those same body bytes. The public key and the signature are lowercase hex when `sl` writes them; `so` accepts either case. A line that is not a 32-byte key and a 64-byte signature is `TYPE_MISMATCH`. A well-formed signature that does not verify is `SIG_INVALID` with kind `sec`. Removing the line leaves the BLAKE3 bundle, which still opens and does not claim an author.

The transparency log is a list on this VM. `la` appends the raw 32-byte BLAKE3 of the current body. It does not write the log into the bundle. `lr` of an empty log is `""`, not the hash of an empty tree, so an absent log is not a root. `lp` pushes the inclusion proof of the first time that digest was appended:

```
include <index> <size> <sibling> <sibling>...
```

`index` and `size` are decimal with no leading zero. `size` is the leaf count. The siblings are the audit path, each 64 hex digits. The tree is the RFC 6962 shape with BLAKE3 instead of SHA-256. The leaf hash is BLAKE3 of `0x00` followed by the 32-byte digest. A node hash is BLAKE3 of `0x01` followed by the left child and the right child. For `n > 1`, `k` is the largest power of two strictly less than `n`, and the parent is the node hash of the left `k` leaves and the right `n - k` leaves. The path is that recursion's sibling hashes, inner proof first. A one-leaf tree has an empty path. `so` rebuilds the root from the bundle's digest, the index, and the siblings, and compares it to `lr`. The proof's `size` must be this log's length. A proof that does not match is `INTEGRITY_FAIL` with kind `sec`. A bundle with no `include` line does not consult the log and does not claim inclusion. `lp` before any matching `la` is `BOUNDS`.

`zown keep export file.zn -o out.sync` checks the program, runs it, and writes the bundle. It fsyncs the file and the directory that holds it. A crash after that command returns still has those bytes. A crash in the middle of the write can leave a short file; `verify` then rejects it. `zown keep verify out.sync` opens the bundle in a fresh VM and prints `ok` and the head. That VM's log is empty, so a bundle that carries an `include` line does not verify there. It does not apply a patch to running code.

The manifest `module` block's `content` is `zown:` plus the BLAKE3 of the source bytes. `sig` is `ed25519:` plus the signature of those bytes when `ZOWN_SIGN` is a 64-hex seed, and null otherwise. `log` stays empty. An absent proof is not written down as if it were valid.

`mm` writes `gs` to the path. The bytes go to a temporary file in the same directory, that file is fsynced, then it replaces the path, then the directory is fsynced. A crash before the replace leaves the previous file. `mo` reads the file into an exclusive `buf`. `ml` reads it and replaces the graph. The bytes must be a snapshot: empty, or lines `v name` and `e src label dst`, each line ended by a newline. A short file, a bad line, or bytes that are not UTF-8 is `INTEGRITY_FAIL` with kind `sec`. A missing file is `BOUNDS`. A directory is `TYPE_MISMATCH`. The path rules are the same as `fr`.

The column table is not the graph. `tc` appends a column name. `tu` pops one cell per column, top of stack last, and stores the row. `tq` pushes the cells of one column joined by newlines, with no extra blank line. `»` `→` `«` do not read the table.

`mg` parses a snapshot and replaces the graph with the union of its vertices and edges and the ones already stored. Vertices are sorted by name. Edges are sorted by source, label, then destination. An edge from either side is kept, so two parents of the same source both remain. Merging A then B prints the same `gs` as merging B then A. A snapshot `mg` cannot read is `TYPE_MISMATCH`.

`cases_v2/graph` is the two-hop query and its head. `cases_v2/signed` opens an unsigned bundle and the signed bundle of the same graph. `cases_v2/log` appends, proves, and opens. `cases_v2/map` writes the snapshot and loads it back. `cases_v2/table` scans two columns. `cases_v2/merge` unions two snapshots in either order. `errors_v2/bundle_bad` is a trailer of 64 zeros. `errors_v2/signed_bad` is a flipped signature. `errors_v2/include_bad` is a proof on an empty log. `errors_v2/proof_absent` is `lp` with nothing logged. `errors_v2/map_short` and `errors_v2/map_load` open a short file. `errors_v2/map_denied` is `mm` without `` `d ``.

## 27. The control plane — **implemented (M15 log, M29 swap and two peers; oracle + Rust VM)**

What runs is a numbered log, a signed replacement of one word, and two peers on `[::1]`. Events are numbered from 1 in the order the program causes them. There is no clock. On-device inference stays design-only (`DESIGN.md` §8).

Each line is:

```
seq content version trace kind rest
```

Until the program sets them, content, version, and trace are `-`. `ch` sets the content tag from 64 hex digits (lowercase when stored; hash a string with `h3` first). `vr` sets the version and `td` sets the trace id. Both are one word. Tags apply to later lines. They do not rewrite earlier ones.

| Word | Stack | Result |
|------|--------|--------|
| `ch` | `$hex$ ch` | set the content tag. Not 64 hex digits is `TYPE_MISMATCH` |
| `vr` | `$word$ vr` | set the version tag |
| `td` | `$word$ td` | set the trace id |
| `sp` | `$name$ sp` | open a span. The log kind is `open` |
| `se` | `se` | close the innermost span. The log kind is `close`. No open span is `TYPE_MISMATCH` |
| `nt` | `$text$ nt` | append a note. The text may contain spaces. A newline or an empty string is `TYPE_MISMATCH` |
| `wn` | `$name$ $value$ wn` | declare what `name` should be. Both are one word. Setting it again keeps its place and changes the value |
| `ob` | `$name$ $value$ ob` | record the actual word. The log kind is `obs`. If a want exists and matches, the next line is `meet`. If it differs, the next line is `drift` |
| `df` | `df` | push the drift report. One line `name want have` for each want that is unmet, in the order they were declared. A missing observation is `-`. Every want met, or no wants, pushes `ok` |
| `rm` | `$code$ $note$ rm` | remember a one-word note for a fault code. It is not run |
| `lg` | `lg` | push the log. Empty is `""` |
| `cs` | `[body] cs` | exclusive `buf` of the body's canonical text |
| `sw` | `$name$ seed sig [test] [body] sw` | replace the `wd` word `name` after the signature and the test |

`cs` writes one line per node. A leaf is the tag, one space, and the payload: `int 1`, `str hi`, `name go`, `op .`. A string escapes `\`, CR, and LF. A nested block is a `blk` line, indented children, and `end`. The text ends with a newline when it is not empty.

`sw` checks three things, in order. The name is a word `wd` already registered, else `BOUNDS`. The signature is Ed25519 over that canonical text, checked the way `ev` checks one, with the public key derived from the 32-byte seed. A bad signature is `SIG_INVALID` (kind `sec`) and the old word stays. The test then runs the way `ts` runs, with the new word already installed. If the test does not leave exactly one truthy value, the old word is restored and that trap propagates. A passing test keeps the new word and logs `swap name`.

`~s` carries the sender's trace and wants (§14). `~r` installs them before the program continues, so a later `ob` on the receiver sees the sender's want. `df` on each side then reports the same drift, or `ok` when every want is met. `conformance/fleet_pair.py` runs that pair. Both logs name the trace id the client set with `td`.

Every runtime fault is a log line `fault CODE op note`, written when the fault is raised. `op` is `-` when the fault has none. `note` is the `rm` note for that code, or `-`. A fault caught by `ty` is still in the log; `ty` itself still pushes `err(CODE)` and nothing else. The note is a record of a known response. It does not replace the running program.

`zown watch file.zn` checks the program, runs it, and then prints the log. The program's own output comes first. A fault still prints the log, including that fault's line, and the process exits 1.

`cases_v2/intent` declares a want, watches it drift and then meet, and records a `DIV_ZERO` whose note was set with `rm`. `errors_v2/span_empty` is a bare `se`.

## 28. The frontend — **implemented (M16 lexer, M19 parser, M23 lowering and boot image)**

Stage-0 is still the Rust toolchain and this Python VM. The lexer and the parser are also Zown programs, `zown/std/lex.zn` and `zown/std/parse.zn`. They are not loaded with the other std words.

`zown stage file.zn` places the file's text in `z` and runs `lx`. Two host words make that program possible. `hd` pushes the first character of a string, one code point. An empty string is `BOUNDS`. `tl` pushes the rest. An empty string stays empty. Anything that is not a string is `TYPE_MISMATCH` (`cases_v2/head`).

`lx` prints one line per token: the kind, a space, and the raw lexeme. Comments are not printed. A string's lexeme includes both `$` quotes and the escape characters as they appear in the source. The scanner still reads escapes, so `\$` does not end the string. The host lexer (`token_dump`) prints the same lines for every program it accepts. `zown stage zown/std/lex.zn` is the fixed point: the lexer tokenizes its own source, and the dump matches the host. `conformance/stage_parity.py` runs that same program through `zownc native`.

`zown stage parse file.zn` binds the host token dump to `d` and runs `px`. That dump is the text `lx` prints. `px` prints the canonical AST, and the host parser prints the same text. The fixed point is `zown stage parse zown/std/parse.zn`. `conformance/parse_parity.py` runs that program through `zownc native`.

The canonical AST is one node per line. A block is a `blk` line, the nodes inside indented two spaces, and an `end` line at the block's own indent. A leaf is the node tag, one space, and the raw lexeme:

```
int 007
float 1.50
str $a\n$
name x
bind :x
move 'x
cap `t
op +
blk
  int 1
end
```

The lexeme is the source text, not the value the host stores on the node. `007` stays `007`. `1.50` stays `1.50`. A string keeps both `$` quotes and the escape characters. A real newline inside a string stays inside the lexeme, and the dump's token separator is the newline after the closing `$`. Comments are absent, because the dump has already dropped them. `zown ast` still prints JSON for debugging. That JSON is not this text.

An integer literal past the `int` range, a file the host lexer rejects, and a file the host parser rejects (`REPAIR_SYNTAX`, including a block nested past 256) stay host errors. This slice does not reimplement them.

`zown stage lower file.zn` binds that canonical AST to `a` and runs `lw` from `zown/std/lower.zn`. `lw` prints the IR text `zownc ir` prints. A nested block is finished, and given the next block id, before the `push.blk` that names it. The fixed point is `zown stage lower zown/std/lower.zn`. `conformance/stage2_parity.py` runs that program through `zownc native` as well.

`zown stage emit file.zn` binds the source to `z` and runs `ex` from `zown/std/emit.zn`. The source is the print subset from §29 (`$text$ pr` and `$text$ .`). `ex` fills a 512-byte `buf` with the boot sector and the command writes those bytes. They are the bytes `zownc bare` writes. The sector is the one loadable image this milestone emits. It does not recompile Zown. Stage-0 still builds the compiler: `zownc native` runs it in-process, and `zownc native -o` writes an executable. Both print the sector as lowercase hex. Those bytes match `zownc bare`. `stage2_parity` boots the linked image in QEMU the way `bare_boot.py` does.

## 29. Bare metal — **implemented (M17, boot sector)**

`zownc bare file.zn -o boot.bin` writes a 512-byte PC boot sector. The program may only print string literals: `$text$ pr` prints the text, and `$text$ .` prints it and then a newline. Anything else is refused. A NUL in the text is refused. Text that does not fit the sector is refused.

The sector runs in 16-bit real mode. The BIOS loads it at `0x7C00`. It writes each character to the VGA text buffer at `0xB8000` with attribute `0x07`, 80 columns to a row. A newline starts the next row. The same bytes, including newlines, are written to port `0xE9` so a host without a framebuffer can see them. After the text, the sector runs `int 0x20`. The handler stores `0xB1` at linear address `0x8000` and returns with `iret`. Then the CPU halts.

This is the text on the screen and one software interrupt. It is not a long-mode kernel. `examples/bare.zn` prints `Zown`. `conformance/bare_boot.py` boots that image in QEMU and reads the VGA cells back.

### Long mode — **implemented (M32, stage-0 image)**

`zownc kern file.zn -o kern.bin` writes a floppy image of the same print subset. The real-mode loader may use `int 0x13` to read the rest of the disk. The kernel that runs afterwards does not execute `int`.

It enters 64-bit mode with paging on. The first page tables identity-map the low 2 MiB as one page. The kernel writes the printed characters to `0xB8000` with attribute `0x07`, 80 columns to a row, and the same bytes to port `0xE9`. A newline starts the next row. Text that would reach row 24 is refused. A byte `0x64` at `0x7E01` means those instructions ran in long mode.

The programmable interval timer is wired to IRQ 0, about 1 kHz. The fourth tick stores the character `4` at row 24, column 0. The count is also the qword at `0x7E08`.

The kernel then installs a page table that leaves physical page `0x5000` not present and loads that address. The page-fault handler stores `0xF1` at `0x7E00`, the faulting address at `0x7E04`, and the character `F` in the next status cell. It halts. A reset is not the report. From M34 that load is made by user code at CPL 3 (below). It is not a shell and not a driver.

`conformance/kern_boot.py` boots the image in QEMU and reads the line, the tick cell, and the fault. `zownc bare` is unchanged.

### Ring 3, `syscall`, two tasks — **implemented (M34–M38, tech preview)**

The same image continues past the fourth tick. This section is the whole contract; the kernel is a demonstration of privilege separation, not an operating system.

- **Ring switch (M34).** The GDT has user data (`0x2B` with RPL 3), user code64 (`0x33`) and a 64-bit TSS (`0x38`, `RSP0 = 0x70000`). `ltr` loads it. `iretq` enters user code with `RFLAGS = 0x202`.
- **Isolation (M35).** Page-table entries are present, writable and user-accessible, except the page at `0x30000`, which has no user bit. A user read of it is `#PF` with error code `5`. The handler records it and steps over the 2-byte load. Nothing else is protected: every other page of the low 2 MiB, including kernel code and data, is user-accessible. **This is not memory isolation.** There are no per-task page tables.
- **`syscall` (M36, M38).** EFER.SCE, STAR `0x00200018`, LSTAR, SFMASK = IF. The handler saves the user `RSP` at `0x7E50` and runs on the kernel stack `0x6E000`. Number `1` is `write(rdi, rsi)`: `rsi <= 80`, `rdi + rsi <= 0x200000`, and the range clear of `0x30000..0x30FFF`, else `rax = -1`. A good call writes the bytes to VGA row 23 (attribute 7) and returns the length. Any other number stores AL at `0x7E14` and returns `0x77`. The handler clobbers `rax rcx rdx rsi rdi r8 r11`. There is no syscall table, and a user pointer into an unmapped page faults in the kernel (no fixup).
- **Two tasks (M37).** Two user routines increment dwords at `0x7E24` and `0x7E20`. On each timer tick from ring 3 (ticks 5 to 11) the handler swaps the saved `RIP` and `RSP` with a slot at `0x7E40`/`0x7E48`. Only `rax` and `rdx` are saved, which is enough because the tasks touch no registers. At tick 12 the running task is sent to the `0x5000` load, which ends the run with the `0xF1` report.
- **Report area.** `0x7E00` `F1` fault / `EE` unexpected vector / `E0` a present page; `0x7E01` `64` long mode; `0x7E04` CR2; `0x7E08` tick count (12); `0x7E10` faulting CS (`0x33`); `0x7E11` its error code (`4`); `0x7E12` kernel-page error code (`5`); `0x7E14` syscall number; `0x7E15` its result (`0x77`); `0x7E16` bad `write` result (`0xFF`); `0x7E17` good `write` result (`2`); `0x7E20` and `0x7E24` task counters; `0x7E40`/`0x7E48` the other task's saved `RIP`/`RSP`; `0x7E50` the user `RSP` during a syscall.
- **Not provided:** per-task address spaces, a scheduler beyond swap-on-tick, general register save, a syscall table, user-memory fault recovery, SMP, a shell, drivers. Drivers are G11 in `FEATURE_COMPLETION.md`.
