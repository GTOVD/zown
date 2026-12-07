# Release plan — from M36 to a tagged `v0.2.0`

Written 2026-12-06 for a less capable agent to execute **one task at a time**.
Read `AGENTS.md` first, then this file top to bottom. This file is the work
list; `docs/PLAN.md` stays the status board. When a task is done, tick it here
**and** keep `PLAN.md`'s Status Board in sync (that is the existing slice rule).

## What "release" means here

`v0.2.0` — **feature-complete first release** (maintainer requirement,
2026-12-06: the language and all the features laid out ship complete, not as
design-only). It ships:

1. The language v0.2 with **every SPEC Part II and DESIGN feature implemented**
   to the definition in [`FEATURE_COMPLETION.md`](FEATURE_COMPLETION.md)
   (Track G, tasks F1–F72). Nothing in SPEC is left *design-only* at the tag
   unless the maintainer moves it out in writing.
2. The Python oracle (`zown`, installable with `pip install .`).
3. The Rust toolchain `zownc` (VM, checker, Cranelift native, WASM v0.1 + the
   v2 subset) as source plus prebuilt binaries from CI for Linux and Windows.
4. The long-mode kernel (`zownc kern`) running a Zown program in ring 3.

It does **not** ship: SMP, a shell, or wire-compatible QUIC. It **does** ship
hardware control (maintainer decision 2026-12-06): host adapters F60a–i and
kernel drivers F64–F71, each signed off on real hardware in
`docs/HARDWARE_SIGNOFF.md` (F72). Say all of this in the release notes (R16).

## Rules for the executing agent

- One task = one commit, subject `R7: short title`, trailer
  `Co-authored-by: Cursor <cursoragent@cursor.com>`.
- Before and after **every** task run the oracle gate (below). If it was green
  before and red after, revert your change; do not "fix forward" a broken gate.
- Never change observable semantics (anything a golden prints) unless the task
  says so. If a task would, **stop** and write the question at the bottom of
  this file under *Stopped / questions*.
- Windows machine: use `C:\Python39\python.exe -X utf8`, Rust needs
  `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu`,
  `CARGO_TARGET_DIR=<repo>\zownc\target`, QEMU at `C:\Program Files\qemu` on
  `PATH`. Do not change `rust-toolchain.toml`.
- Do not hand-edit goldens. `--bless` only when a task says so.
- Edit files with a tool, not by regex over whole files. Keep LF endings.
- Never push a failing gate. Pushing a passing commit is expected.

### The gate (copy-paste)

```
python tests/test_zown.py ; python tests/test_examples.py
python conformance/run.py ; python conformance/v2.py ; python conformance/check.py
cd zownc ; cargo build ; cargo test -- --skip llvm_exe ; cd ..
python conformance/ast_parity.py ; python conformance/vm_parity.py
python conformance/ir_roundtrip.py ; python conformance/check_parity.py
python conformance/native_parity.py
python conformance/kern_boot.py ; python conformance/bare_boot.py
```

Expected today: 152 unit tests; goldens 20 / 130 / 18; parity 95 / 150 / 95 /
18 / 150 with `0 diff`; both boot runners `2 booted, 0 failed`.

---

## Track A — Release hygiene (do first; no semantics)

- [x] **R1. LICENSE.** `pyproject.toml` says MIT but there is no `LICENSE` file.
  Add `LICENSE` (MIT, holder "GTOVD" as in the git author; ask the maintainer
  if unsure). Done when: file exists, `pyproject.toml` `license` agrees.
- [x] **R2. Python floor.** Debt in PLAN: `pyproject` says `>=3.10`, 3.9 passes.
  Decision (recommended, change only if the maintainer says otherwise): lower
  to `>=3.9`. Edit `pyproject.toml` and the `AGENTS.md` Environment line.
  Done when: the gate passes on `C:\Python39` and CI runs 3.9 and 3.12.
- [x] **R3. CI covers the whole gate.** `.github/workflows/ci.yml` currently runs
  only part of it. Add: `vm_parity`, `ast_parity`, `ir_roundtrip`,
  `check_parity`, `kern_boot`, `bare_boot` (QEMU is already installed there),
  and a second job on `windows-latest` that runs the Python suites only.
  Done when: one push shows every step green in GitHub Actions. If a step is
  red only on CI, record the log line under *Stopped / questions*; do not
  delete the step.
- [x] **R4. Cross-platform line endings.** Add a repo-root `.gitattributes`
  with `* text=auto` plus `*.zn text eol=lf`, `*.out text eol=lf`,
  `*.rs text eol=lf`, `*.py text eol=lf`, `*.md text eol=lf` (keep
  `conformance/.gitattributes` for `iofix`). Done when: `git add --renormalize .`
  produces no content diff on Linux CI and the gate is still green here.
- [x] **R5. Version single-sourcing.** Version is in `pyproject.toml`,
  `zownc/Cargo.toml` (`workspace.package`), and printed by `zown --version` /
  `zownc --version`. Add a unit test asserting all three read `0.2.0-dev`
  (set them to that now; R19 sets `0.2.0`). Done when: test passes.

## Track B — Correctness debts that a user would hit

- [x] **R6. `big` budget.** PLAN debt: `2 b 1000000000 pw` allocates ~125 MB.
  Add a fixed limit (recommended: results above 1 MiB of limbs →
  `BOUNDS` `.zerr`, new row in SPEC §19, golden in `conformance/errors_v2/`,
  same limit in `zownc/crates/zown-vm`). Order: SPEC row → oracle → golden
  (`--bless` that one runner) → Rust → both parity runners. Done when: both
  VMs agree and the gate is green.
- [x] **R7. `ty` recursion/exponential guard.** Same debt, second half. Only if
  R6 is done: write a golden that shows `ty`-wrapped recursion hits the existing
  recursion trap (`errors_v2/recursion`) rather than hanging. If it hangs,
  stop and ask.
- [ ] **R8. Float formatting.** `$fmt_f64` in WASM is exact only for dyadics.
  Smallest honest fix: make the oracle and WASM both print the shortest
  round-trip form (Ryu or Grisu3). Do **not** change the oracle's output for
  values that already print correctly; add goldens for `0.1`, `0.3`, `1e21`,
  `5e-324`. If the work grows past about 300 lines, stop and ask whether to
  instead mark non-dyadic floats `UNSUPPORTED` in WASM (document it).
- [ ] **R9. WASM refusals are documented.** Confirm `docs/WASM.md` lists every
  word still answering `UNSUPPORTED`, and `zownc wasm` prints that list with
  `--help`. Done when: doc and help agree (test by grepping the help in a unit
  test).
- [ ] **R10. `zownc llvm` is clearly optional.** Document in README that it
  needs `clang` and `libzown_rt.a`; make `zownc llvm` fail with one clear
  sentence when `clang` is missing (it currently says `clang: program not
  found`). Done when: `cargo test` has a test for that message that does not
  need clang.

## Track C — Density audit (needs a human)

- [ ] **R11. Prepare the audit table.** Write `docs/AUDIT.md`: one row per
  provisional token (`at b gr rq hv wr st ck vadd… ?? '`, plus M18–M36 words),
  columns: token, meaning, chars, closest alternative, collision risk. No code
  changes. Done when: table complete.
- [ ] **R12. MAINTAINER GATE.** Stop. Ask the maintainer to mark each row
  *keep* / *rename to X*. Do not proceed to R13 without that answer.
- [ ] **R13. Apply renames (only if any).** One SPEC edit, then implement in
  `zown/`, `zownc/`, goldens via `--bless`, `tests/`, docs, `examples/`.
  Retired spellings become *unbound*, not aliases (decision D6). If none are
  renamed, tick this and remove the word "provisional" from SPEC Part II's
  header.

## Track D — Kernel to a defensible demo (QEMU only, `kern.rs` + `kern_boot.py`; drivers continue in G11)

Each task keeps `kern_boot.py` and `bare_boot.py` green and adds one check.
Report area is `0x7E00`; new bytes go at the next free offset, bump the dump
size in `kern_boot.py` (`xp /32bx`) if you pass `0x7E1F`.

- [x] **M37a. Second task body.** Add label `user2` (loop: `inc byte [0x7E20]`,
  no registers) and make the existing user code loop `inc byte [0x7E21]` after
  its faults are handled. No switching yet. Done when: unit test in `kern.rs`
  asserts both labels resolve; boot still reports M34–M36 values.
- [x] **M37b. Interrupts in ring 3.** Run user code with `RFLAGS = 0x202`
  (IF set) so the timer interrupts it; TSS `RSP0` already gives the stack.
  The timer handler must `EOI` and `iretq` back. Done when: tick count at
  `0x7E08` still ends at 4 and a user loop made progress between ticks.
- [x] **M37c. Switch on tick.** In the timer handler, swap the saved `RIP`
  and `RSP` in the interrupt frame between two slots (init slot 2 to
  `user2`/its own stack `0x66000`). Tasks use only memory increments, so no
  other state needs saving. Done when: after 12 ticks both `0x7E20` and
  `0x7E21` are non-zero; `kern_boot.py` asserts it.
- [x] **M37d. End of run.** After the tick budget, jump to the existing
  `0x5000` fault so the run still ends with `0xF1`. Done when: all earlier
  assertions still pass.
- [x] **M38a. `write` syscall.** Syscall `1`: `rdi` = pointer, `rsi` = length.
  Validate: pointer and pointer+length below `0x200000`, not in `0x30000` page,
  length ≤ 80, else return `-1` in `rax`. Copies bytes to VGA row 23 and port
  `0xE9`. Done when: user code writes `ok` and `kern_boot.py` finds it on row 23
  and in the `0xE9` log.
- [x] **M38b. Bad pointer.** User calls `write` with a pointer into `0x30000`;
  assert `rax = -1` is stored at `0x7E16` and nothing printed. Done when:
  boot check asserts it.
- [x] **M38c. Kernel stack for `syscall`.** `sys` currently runs on the user
  stack. Switch to a fixed kernel stack (`0x6E000`) on entry and back before
  `sysretq`. Done when: boot unchanged and a test overwrites user `RSP` with
  a non-mapped value before `syscall`, still returns.
- [x] **M39. Freeze.** `docs/PLAN.md` M32–M38 marked *tech preview*; SPEC §29
  states exactly what the kernel does and does not isolate (one page, no
  per-task tables). Add a `conformance/kern_boot.py` header comment listing the
  report bytes `0x7E00–0x7E21`. No new behaviour.

## Track E — Packaging and docs

- [ ] **R14. Install check.** In a clean venv: `pip install .` then
  `zown run examples/hello.zn` (use whichever example exists), `zown check`,
  `zown --version`. Put the three commands in `docs/INSTALL.md`. Done when:
  they work on Windows and on CI Linux.
- [ ] **R15. Quickstart.** `docs/QUICKSTART.md`: 10 programs, each ≤ 10 lines,
  each with its exact expected output, each also added under `examples/` and
  covered by `tests/test_examples.py`. Done when: the examples test runs them.
- [ ] **R16. Release notes.** `docs/RELEASE_NOTES_0.2.0.md`: what ships (list
  above), what is design-only, what is refused by WASM, known debts left,
  kernel demo caveats, the exact gate numbers. No marketing language.
- [ ] **R17. Binaries in CI.** Add a `release` workflow on tag `v*`: build
  `zownc` (release profile) for `ubuntu-latest` and `windows-latest`, run the
  parity runners against that binary, upload `zownc-<os>.zip` plus
  `kern.img` (built from `examples/bare.zn`) and `SHA256SUMS` to the GitHub
  release. Done when: a dry run via `workflow_dispatch` produces the
  artifacts. Do not publish yet.
- [ ] **R18. Docs link check.** Script `conformance/doclinks.py`: every
  relative markdown link in `README.md` and `docs/*.md` resolves; every SPEC
  section referenced from `AGENTS.md`/`PLAN.md` exists. Add to CI. Done when:
  it passes.

## Track G — Feature completion

Moved to [`FEATURE_COMPLETION.md`](FEATURE_COMPLETION.md) (F1–F72, including hardware). It is the
largest track. **R20 requires every F task ticked or moved out by the
maintainer.** Tick them in that file, and mirror the Status Board in `PLAN.md`.

## Track F — Release gate

- [ ] **R19. Version bump.** Set `0.2.0` in `pyproject.toml`, `Cargo.toml`,
  and the R5 test. Update `README.md`'s "Next is …" to the post-release plan
  (write it as three bullets from the debts still open).
- [ ] **R20. Full gate on both OSes** (and every F task done). Run the gate locally (Windows) and read
  the CI run on Linux. Paste both outputs into
  `docs/RELEASE_NOTES_0.2.0.md` under "Verified". Done when: every line is
  green. Any red → *Stopped / questions*; do not tag.
- [ ] **R21. MAINTAINER GATE — tag.** Stop and ask the maintainer to approve.
  On approval only: `git tag -a v0.2.0 -m "Zown v0.2.0 tech preview"` then
  `git push origin v0.2.0`, wait for the `release` workflow, verify the
  assets and checksums by downloading them once.
- [ ] **R22. After release.** Move this file's checkboxes into `PLAN.md`'s
  history, set "Last updated", open the next milestone list from the debts
  still open (R8 if skipped, LLVM, SIMD lowering, `buf` spec, WASM lane ops).

---

## Order and dependencies

```
R1 R2 R3 R4 R5        (any order; R3 after R2)
   └─ R6 → R7          R8, R9, R10 independent
R11 → R12 (human) → R13
M37a → M37b → M37c → M37d → M38a → M38b → M38c → M39
R14 R15 (after R2) → R16 → R17 → R18
all above → R19 → R20 → R21 (human) → R22
```

Tracks A–D and G can interleave; do not start R16 until B, D and **all of G**
are finished so the notes are true. Human gates are **R12**, the F30 rules
review, and **R21** (and any stop below).

## Stopped / questions

*(the executing agent appends here; nothing is stopped yet)*

- 2026-12-06 R3 note: CI was red before R3 for three real reasons, all fixed: a unit test needed a built `zownc` (fresh clones failed), `setup-python` has no 3.9 on ubuntu-26.04 (pinned 24.04), and the native-exe tests could not find rlibs under cargo's new build-dir layout (`zown-codegen` `lib_dirs`). `llvm_exe` is skipped in CI until F61. Run 28663ea is green on Linux and Windows.
