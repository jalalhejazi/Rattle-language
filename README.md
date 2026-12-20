# Rattle for Agentic DevOps validation

When an AI agent prepares a release, the check that guards production has to be right for
**every** input, and the check that runs has to be the check that was reviewed. This repo
tests that idea with [Rattle](https://github.com/anthropics/rattle), Anthropic's research
language that proves code correct down to the machine code.

> **Learning project.** Rattle is a research preview, not for production. The Rattle files
> here are not compiled yet. The Rust half runs today in Docker. Not affiliated with Anthropic.

![The pipeline, the gate the agent runs before queueing it, and Rattle's chain from contract to machine code](docs/rattle-pipeline.svg)

## Why Rattle

| | Proves the rule for every input | Proof reaches machine code | Systems code, no garbage collector |
|---|:---:|:---:|:---:|
| Tests, linters, policy-as-code | ✗ examples only | ✗ | – |
| Rust | ✗ memory safety only | ✗ | ✓ |
| SPARK, Dafny, F*, Lean, Coq | ✓ | ✗ compiler trusted | some |
| CompCert | ✗ proves the compiler, not your program | ✓ | ✓ (C) |
| CakeML | ✓ | ✓ | ✗ |
| **Rattle** | **✓** | **✓** | **✓** |

*This comparison is a summary, not taken from Rattle's documentation.*

**What that buys Agentic DevOps:**

1. **The proof covers the binary that gates the release.** Other verifiers prove the source and
   trust the compiler. Rattle's backends prove that compiling preserves the meaning, all the way
   to the x86 bytes.
2. **People review the rule, not the code.** The rule is a contract that fits in six lines. The
   agent writes the body and the proof, and the compiler checks them. Rattle ships Agent Skills
   so a model can write both.

   ```rattle
   pub fn check_scaling(min: u8, max: u8, replicas: u8) -> u8
       ensures { result ≡ 0 → 1 ≤ min }
       ensures { result ≡ 0 → min ≤ max }
       ensures { result ≡ 0 → max ≤ 20 }
       ensures { result ≡ 0 → min ≤ replicas }
       ensures { result ≡ 0 → replicas ≤ max }
   ```
3. **It covers every input, not just samples.** Three `u8` inputs can still be tested
   exhaustively: this repo runs all 16.7 million cases. With three `u32` inputs there are
   7.9 × 10²⁸ cases, which no test can run, but a proof still covers them.
4. **Mistakes are compile errors, not run-time surprises.** Overflow on `a + b` is a proof
   obligation, not a panic or a silent wraparound halfway through a rollout.
5. **It looks like Rust, and you can adopt it gradually.** You get ownership and no garbage
   collector. Start in the Rust dialect with no proofs, then add contracts one function at a time.
6. **The trusted parts are named.** Rattle lists what it still trusts: the front end
   (source → MIR), its proof checker AnTT, a tested x86 model, and the hardware.

**Limits today:** it is a research preview, it is unaudited, and it runs on x86-64 Linux only.
Bootstrapping the compiler needs 32 GiB of memory and several hours.

## The demo

The release has 8 stages, BUILD → DEV → TEST → STAGE → PROD-01…04, and each stage has 25
variables: 200 values in all. Before the agent queues the release, it must pass these rules:

| Rule | Check | Written in |
|---|---|---|
| V1 | Every stage has the same 25 variable names | Rust dialect |
| V2 | Secrets are `$(...)` references, never values | Rust dialect |
| V3 | 1 ≤ min ≤ replicas ≤ max ≤ 20; CPU, timeout and retry within range | **Rattle** (proved) |
| V4 | No Debug logging and no beta features in production | **Rattle** (proved) |
| V5 | Production endpoints point at their own stage | Rust dialect |

Parsing strings is low-risk, so it stays in the Rust dialect. The verdicts must never be wrong,
so they are Rattle functions with contracts.

## Run it

You need only Docker. Run from the repo root:

```sh
# validate the 200 values: PASS, exit code 0
docker run --rm -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && ./vv /src/pipelines/program4/vars'

# five samples, one fault each: each FAILs on its rule, exit code 1
docker run --rm -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && for d in /src/pipelines/program4/samples/*; do ./vv $d; echo "  exit=$?"; done'
```

Result on 2026-12-20: the good set passes, the five samples fail on V1–V5, and all 15 unit tests
pass. See [docs/RUNNING.md](docs/RUNNING.md) for the step-by-step guide, Windows commands,
troubleshooting and the full recorded run.

## Repo layout

| Path | Contents |
|---|---|
| `src/variables.rt`, `proofs/` | Rattle contracts, and proof holes to fill (not compiled yet) |
| `rust-dialect/validate_vars.rs` | The validator and its 15 tests (runs today) |
| `pipelines/` | The Azure DevOps pipeline, the stage template and the 8 variable files, plus fault samples |
| `tools/gen_program4_vars.py` | Regenerates the variables: `--seed 4` always gives the same 200 values |
| `docs/` | The diagram and the run guide |

## License

[MIT](LICENSE) © 2026 Jalal Hejazi, for this repo only. Rattle itself is Anthropic's, under the
Apache License 2.0.
