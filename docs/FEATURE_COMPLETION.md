# Feature completion — every design-only item becomes real before `v0.2.0`

Written 2026-12-06. This is **Track G** of [`RELEASE_PLAN.md`](RELEASE_PLAN.md).
The maintainer's requirement: the language and all the features laid out in
`SPEC.md` Part II and `DESIGN.md` ship **complete** in the first release. The
release does not tag until every task below is ticked or the maintainer moves
it out in writing (see *Scope decisions*).

Read `AGENTS.md`, then `RELEASE_PLAN.md` rules (one task = one commit, gate
before and after, revert rather than fix forward). This file only adds the
feature work.

## What "complete" means for one feature

A feature is complete only when **all** are true. A task that skips one is not
done:

1. `SPEC.md` section written first and marked *implemented* (not design-only).
2. Oracle (`zown/`) implements it; every runtime failure is a `.zerr` with a
   row in SPEC §19 and a golden in `conformance/errors_v2/`.
3. A success golden in `conformance/cases_v2/` (`.zn` + `.out`), blessed once.
4. Checker rules only where sound (`tests/test_zown.py::test_check_corpus_has_
   no_false_positives` stays green); a `conformance/check/` golden per rule.
5. Rust VM (`zownc/crates/zown-vm`) matches: `vm_parity` and `ast_parity` pass.
6. Native (Cranelift) and WASM either run it or answer `UNSUPPORTED` with a
   golden. Silent divergence is a bug.
7. Unit tests, CLI help, `MANIFEST.md`/`IR.md`/`WASM.md` if touched.
8. `PLAN.md` Status Board row, `Last updated`.

**Slice recipe** (use for every task unless it says otherwise):
SPEC text → oracle → goldens (`--bless` that runner only) → unit tests →
checker → Rust VM → parity runners → native/WASM stance → docs → commit.
Tokens follow decision D6: a symbol, then 1–2 characters, max 3, one meaning,
no aliases. A new token needs an `AUDIT.md` row (R11).

## Scope decisions (defaults the maintainer may override)

Hardware cannot be exhibited by an oracle and the project rule is *never stub
what you cannot show*. So, by default:

- **Language-level and software-complete** is the bar: a real, tested software
  implementation of each feature (software GPU pipeline, PCM codecs, loopback
  and in-process multi-node mesh, simulated clock).
- **Host adapters** for physical devices (a real GPU through `wgpu`, a sound
  card, a camera, a radio/LAN beyond loopback+IPv6 UDP, a real DHT on the
  internet) are task **F60** and are **optional for the tag**: each is a
  separate crate behind a capability, off by default, and never changes a
  golden.
- ONNX import is limited to a documented operator subset (F32).
- If the maintainer wants any default changed, edit this section; do not decide
  in code.

## G1 — Pattern destructuring (SPEC §16)

- [ ] **F1.** SPEC: `[a b]` pattern over a tuple/list/block of values binds
  names for the arm body. Write exact scoping (names are global bindings
  per SPEC §3; say whether they are cleared after the arm) and failure rows.
- [ ] **F2.** Oracle `??` destructuring: literal, type, and name positions;
  nested one level. Goldens: `match_destructure`, `errors_v2/match_arity`.
- [ ] **F3.** Checker: arm shape and use-after-bind for destructured names.
- [ ] **F4.** Rust parser + VM + parity; native/WASM stance.

## G2 — Typed style blocks and responsive UI (SPEC §15, §25)

- [ ] **F5.** SPEC: style block grammar from §15 (`layout:`, `pad:`, `bg:`,
  `size:`, `weight:`, `color:`, `radius:`, `role:`, `hint:`, `label:`,
  `hotkey:`), each value typed. Decide the token for a colour literal
  (`#1a1a2e` is not currently lexed) and record it in `AUDIT.md`.
- [ ] **F6.** Lexer + parser (oracle then Rust): colour literal and `key:value`
  pairs inside a style block only. v0.1/v0.2 goldens must not change.
- [ ] **F7.** Typed `Color`, `Spacing`, `Font`, `Transition` values; a style
  error (`bg:5`, unknown key) is a **compile-time** `.zerr` from the checker
  and a runtime trap in `--unchecked`. Goldens both ways.
- [ ] **F8.** Responsive constraints `row|col@600`: layout picks by available
  width in `ly`; golden at two widths.
- [ ] **F9.** Accessibility fields (`role label hotkey hint`) stored on nodes
  and emitted in the manifest; contrast ratio warning as a checker *warning*
  class that never fails `run` (soundness rule: warnings are not faults).
- [ ] **F10.** i18n: translation keys, plural categories (a CLDR-subset table
  compiled in: en, es, ar, ja plus one-other/other), BiDi run reordering for
  layout of Latin + Arabic. Goldens per locale. Document the exact CLDR subset.
- [ ] **F11.** Retained scene graph diff: `ui` updates only changed nodes;
  golden counts repainted rectangles.
- [ ] **F12.** Rust VM parity for F5–F11; WASM answers `UNSUPPORTED` for UI.

## G3 — Typed GPU resources, shaders, PDF (SPEC §15, §25)

- [ ] **F13.** SPEC + oracle: `GpuBuffer`, `GpuPipeline`, `RenderPass` as
  values over the software pipeline (`gp`); capability `` `g ``.
- [ ] **F14.** Shaders as a **Zown subset** (no GLSL/WGSL): define the subset
  (vector ops, `vadd…`, integer math, no loops beyond a bound), a checker
  that rejects anything outside it, and a software executor that runs a
  fragment shader per pixel into a `buf`. Golden: gradient and a blur.
- [ ] **F15.** Compute pass over the same executor: golden = a prefix sum on
  a `buf`.
- [ ] **F16.** PDF exporter: `ui` tree → a valid PDF 1.4 byte stream (text via
  the built-in 5×7 font as vectors). Golden = BLAKE3 of the bytes; a unit
  test parses it back with a tiny reader.
- [ ] **F17.** Rust VM parity for F13–F16.

## G4 — Tensors and on-device inference (SPEC §11, DESIGN §8)

- [ ] **F18.** SPEC: tensor value (shape, dtype from the lane types incl. `i8`,
  `f32`), words for create/shape/reshape/slice, elementwise `+ - * /`,
  broadcast rules (exact, one page), `matmul`, `sum`, `max`, `softmax`
  defined on **integers and f64 with explicit rounding** so results are
  bit-reproducible. Failure rows (`BOUNDS`, `TYPE_MISMATCH`, `OVERFLOW`).
- [ ] **F19.** Oracle tensors: values, create/reshape/slice. Goldens.
- [ ] **F20.** Oracle ops: elementwise, broadcast, matmul, reductions. Goldens
  including overflow and shape errors.
- [ ] **F21.** Quantised `i8` path: scale + zero-point matmul with i32
  accumulator; golden compares against the f64 path within a stated bound.
- [ ] **F22.** Model format `ZownModel`: a manifest-described list of
  (layer, weights buf). Layers: dense, relu, softmax, conv2d (3×3, stride 1).
  Word `mi` runs a model on a tensor. Golden: a 2-layer MLP classifying a
  fixed 4-pixel input.
- [ ] **F23.** Capability `` `m `` (model access) and a budget (max ops per
  `mi`); over budget is a `.zerr`.
- [ ] **F24.** Rust VM parity (integer paths exact, f64 paths bit-equal by
  using the same operation order).
- [ ] **F25.** Federated hook: `gd`-free, capability `` `m ``: `gz` returns the
  gradient of a dense layer for one batch; `ga` adds two gradients. Golden =
  a fixed 2-node average. No raw data leaves (the word signature takes only
  weights and a gradient).
- [ ] **F32.** ONNX subset importer (`zownc model import x.onnx`): Gemm,
  Relu, Softmax, Conv, Add only; any other operator is a named error. Needs a
  checked-in ~5 KB `.onnx` fixture and a hand-written protobuf reader (no
  library). Golden: import → `mi` → same output as F22's hand-built model.

## G5 — Security hygiene (DESIGN §2.5, SPEC §20)

- [ ] **F26.** `Secret[T]`: a value kind that cannot be printed, compared with
  `=`, or stored in a manifest/log. SPEC rows; goldens that each forbidden
  use traps; the checker rejects the provable ones.
- [ ] **F27.** Constant-time ops: `ct=` on bufs/strings compares in fixed time
  (oracle: iterate full length, no early exit; document that timing is
  asserted by structure, and add a Rust test that counts compared bytes).
- [ ] **F28.** Secure RNG: capability `` `x `` and `rn`-like word (pick a
  free token) reading the OS CSPRNG; seedable only in tests via
  `ZOWN_RNG_SEED` so goldens stay deterministic.
- [ ] **F29.** Capability rate limiting: `gr` can carry a budget
  (`N` uses per tick/total); exceeding it is `CAP_DENIED` with `kind sec`
  and a retry hint. Goldens.
- [ ] **F30.** Mutable reference `"x` (reserved sigil, decision D4): exclusive
  borrow with checker rules (no alias while live), SPEC §20 text first.
  This is the largest soundness risk in the plan: stop and write the rules
  under *Stopped / questions* for maintainer review before coding the checker.
- [ ] **F31.** Compile-time null elimination audit: list every builtin that
  can fail; each must return a `Res` or trap; add a test enumerating
  `WORDS` against a table so a new fallible word cannot be added silently.

## G6 — Identity, transport, discovery, hosting (SPEC §14, §24; DESIGN §3)

- [ ] **F33.** Node identity: Ed25519 key → NodeID → IPv6 address
  (SPEC states the exact hash and prefix). Word `ni`. Golden = fixed seed
  gives a fixed address. Replaces D11's "node id is not an Ed25519 key".
- [ ] **F34.** `ZownTransport` v1 spec: connection id, X25519 handshake, a
  ChaCha20-Poly1305 record layer, ordered reliable streams, loss recovery
  (cumulative ack + retransmit), congestion window (AIMD). SPEC first;
  decide **not QUIC-wire-compatible** and say so.
- [ ] **F35.** Oracle transport over UDP `[::1]`: handshake + one stream.
  Test with an in-process lossy link (drop/reorder by seeded pattern) so
  loss recovery is exercised deterministically.
- [ ] **F36.** Multiplexed streams + flow control; golden with 3 streams.
- [ ] **F37.** Rust transport implementation + `zownc` ↔ `zown` interop test
  (oracle peer talks to Rust peer on loopback).
- [ ] **F38.** Gossip discovery: peers exchange signed peer lists; golden =
  5 in-process nodes converge to one membership set in bounded rounds.
- [ ] **F39.** DHT (Kademlia): XOR metric, k-buckets, `FIND_NODE`,
  `STORE`, `FIND_VALUE`, replication factor k=3; in-process multi-node
  simulation with a seeded topology. Golden: publish on node 1, fetch from
  node 5.
- [ ] **F40.** Content-addressed hosting: `~p`/`~f` (existing bundles) go
  through the DHT and verify BLAKE3 + signature before use; tampering golden.
- [ ] **F41.** Bandwidth/relay roles: a node forwards for others under a
  capability and a byte budget; golden for budget exhaustion.

## G7 — Distribution and the AI patch protocol (DESIGN §7; SPEC §27)

- [ ] **F42.** Signed module-version chain: each module version = hash of
  (parent hash, manifest hash, code hash) signed by the author. Word/CLI
  `zown keep …` already syncs bundles; extend to chains. Goldens: valid
  chain, broken parent, wrong signer.
- [ ] **F43.** Manifest crypto fields (`module` hashes/signatures, currently
  `null`) are computed for real (rule in AGENTS.md: never fabricate; these
  were waiting for M14 — fill them now) and verified on load.
- [ ] **F44.** Transparency log: append-only Merkle log of published
  versions, inclusion proofs (the `lp` machinery exists for events; reuse).
  Golden: proof verifies; a rewritten history does not.
- [ ] **F45.** `SemanticPatch` format: a typed edit (replace word body,
  add rule, change capability set) bound to a base hash, signed, with
  required evidence (the `.zerr` packet it fixes). SPEC first.
- [ ] **F46.** Patch apply: verify signature + base hash + checker passes +
  capability set did not widen without a second signature; then hot-swap via
  the existing replace-one-word path. Goldens for each refusal.
- [ ] **F47.** Patch rollback: telemetry regression (a failing health block)
  restores the previous version automatically. Golden.
- [ ] **F48.** Offline sync: export/import chain + log slice as one file
  (the USB/GitHub path). Interop test between oracle and Rust.
- [ ] **F49.** Conflict resolution without authority: two signed branches
  merge by the existing set-union for data and **refuse** for code with a
  structured `.zerr` naming both heads. Golden.

## G8 — AI control plane (DESIGN §8; SPEC §27)

- [ ] **F50.** Intent: a desired-state document (`StorageNode ≥ 10 in a
  region, p99 < 50`) as typed data; word to set it. SPEC first.
- [ ] **F51.** Reconciler: compares observed telemetry (from the log) to the
  intent and emits actions (spawn, hot-swap, reroute) as data; **never**
  imperative calls from the AI. Golden with a scripted telemetry stream.
- [ ] **F52.** Distributed tracing: a trace id propagates across `~` sends
  and lanes; each hop adds a span; export is a log slice. Golden over 3
  in-process nodes.
- [ ] **F53.** Structured metrics: counters/histograms tagged with module
  hash; percentile computation exact (sorted, no sampling). Golden.
- [ ] **F54.** Manifest `tele.errors` inferred from the program (debt in PLAN):
  derive codes from `ty`/`rq`/`??` conservatively; `zown doc` prints both
  authored and inferred, labelled.
- [ ] **F55.** Self-healing loop test (end to end, in-process): inject a
  `DIV_ZERO` → packet → scripted "AI" emits a `SemanticPatch` → verify →
  hot-swap → telemetry clears → patch recorded as a remediation in the
  manifest. One conformance case, oracle and Rust identical.

## G9 — Native, WASM and bootstrap

- [ ] **F56.** Inline arithmetic and comparisons in Cranelift (today each
  operator calls the VM); `native_parity` unchanged, plus a micro-benchmark
  script showing the speedup (`conformance/bench.py`, informational).
- [ ] **F57.** Deterministic builds: `zownc native -o` twice → byte-identical
  output (strip timestamps/paths); CI test compares SHA-256.
- [ ] **F58.** SIMD lowering for `vf vd vi` ops where Cranelift has the
  instruction; the rest stay on the VM (existing debt for `vu` multiply).
- [ ] **F59.** WASM: lane ops (`^ | pm pn lc`), `buf`, and the v2 values the
  backend still refuses, one task per group; each ends with `wasm_parity`
  extended to include the v0.2 corpus that the module supports.
- [ ] **F61.** LLVM AOT path in CI (clang installed on the job), `-O`
  release exe; deterministic like F57.
- [ ] **F62.** Self-hosting check: the stage-0/stage-1 programs
  (`stage_parity`, `stage2_parity`, `parse_parity`) rebuild the lexer/parser/
  lowerer in Zown. Close any gap so `zown` source compiles `zown` source:
  list what is still host-only in `PLAN.md` M23 and implement the smallest
  missing piece. Done when: stage2 output equals stage1 output.
- [ ] **F63.** Bare-metal path: `zownc kern` consumes a Zown program beyond
  "print only" (arithmetic, loops, the M38 `write` syscall) so a Zown
  program runs as the user task. Depends on Track D (M37–M38).

## G10 — Optional host adapters (not required for the tag)

- [ ] **F60.** One crate per adapter, each behind a capability and a cargo
  feature, none changing goldens: `zown-host-gpu` (`wgpu`), `zown-host-audio`
  (a sound-card sink for the `oe`/`op` PCM), `zown-host-net` (non-loopback
  IPv6), `zown-host-cam` (stub-free: a real capture or not shipped).
  Each gets a smoke test that is skipped when no device exists.

## Suggested order (so each task has what it needs)

```
G1 (patterns) ─┐
G5 F26–F29,F31 ┼─ small, independent, do first
G4 F18–F25 ────┘
G2 UI  → G3 GPU/PDF
G6 identity F33 → transport F34–F37 → F38 → F39 → F40 → F41
G7 F42,F43 (needs F33) → F44 → F45 → F46 → F47 → F48 → F49
G8 F50 → F51 → F52,F53 → F54 → F55 (needs G7)
G9 F56–F59,F61 anytime after the feature they cover; F62 anytime; F63 after M38
F30 (mutable refs) after a maintainer review of the rules
F32 after F22; F60 last and optional
```

Interleave with `RELEASE_PLAN.md` Tracks A–F. Do not run R16 (release notes)
or R19+ until every F task is ticked or moved out by the maintainer.

## Honest size

This is the bulk of the project, not a polish pass: roughly 60 slices, several
(F34–F41 transport and DHT, F22/F32 models, F30 references, F55 end to end)
each comparable to an existing multi-slice milestone. Keep slices small, keep
the gate green, and write down every stop. A feature that cannot meet the
*complete* definition above goes under *Stopped / questions* in
`RELEASE_PLAN.md` instead of being shipped half-done.
