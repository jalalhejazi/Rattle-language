# Running the demo with Docker

You need **Docker** and nothing else: no Rust install, no Rattle compiler. Docker
downloads the official `rust:1-slim` image, compiles the validator inside a
throwaway container, runs it, and removes the container. Your folder is mounted
**read-only**, so nothing in the repo changes.

Tested on 2026-12-20 with Docker 29.5 and `rust:1-slim` (rustc 1.100.1).

## 1. Install Docker and check it runs

- Windows or macOS: install [Docker Desktop](https://docs.docker.com/desktop/) and start it.
- Linux: install [Docker Engine](https://docs.docker.com/engine/install/).

```sh
docker --version          # prints the Docker version
docker run --rm hello-world
```

## 2. Get the code

```sh
git clone https://github.com/jalalhejazi/Rattle-language.git
cd Rattle-language        # every command below runs from here
```

## 3. Download the Rust image (once, optional)

The first `docker run` downloads the image for you. Pulling it first shows the progress.
It takes about 930 MB on disk.

```sh
docker pull rust:1-slim
```

## 4. Validate the good variable set

```sh
docker run --rm -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && ./vv /src/pipelines/program4/vars'
```

Expected output, which ends with exit code 0:

```
PASS  /src/pipelines/program4/vars (8 stages × 25 variables = 200 checked)
      plan  prod-01  replicas 3 (2..4)  peak CPU 4000 m  LogLevel Warning
      plan  prod-02  replicas 5 (3..7)  peak CPU 14000 m  LogLevel Warning
      plan  prod-03  replicas 5 (4..12)  peak CPU 12000 m  LogLevel Warning
      plan  prod-04  replicas 6 (4..8)  peak CPU 8000 m  LogLevel Warning
```

## 5. Watch one fault get caught, and check the exit code

```sh
docker run --rm -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && ./vv /src/pipelines/program4/samples/scaling'
echo "exit code: $?"
```

```
FAIL  /src/pipelines/program4/samples/scaling: prod-04.yml: V3 ReplicaCount 30 is outside MinReplicas..MaxReplicas (4..8)
exit code: 1
```

`docker run` passes the validator's exit code through. That is what a CI step needs:
exit code 1 fails the step and stops the release.

## 6. Run all five fault samples

```sh
docker run --rm -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && for d in /src/pipelines/program4/samples/*; do ./vv $d; echo "  exit=$?"; done'
```

## 7. Run the 15 unit tests

One of the tests runs all 16.7 million `u8` inputs of `check_scaling`, so the build uses
`-O` to keep it under a second.

```sh
docker run --rm -e DEMO_ROOT=/src -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O --test /src/rust-dialect/validate_vars.rs -o t && ./t'
```

```
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## 8. Optional: change a variable and validate again

Edit any file in `pipelines/program4/vars/`, for example set `LogLevel` to `Debug` in
`prod-01.yml`, and repeat step 4. V4 now fails. To restore the original values, run:

```sh
python3 -I tools/gen_program4_vars.py --seed 4    # or: git checkout pipelines/program4
```

## What the command does

| Part | Meaning |
|---|---|
| `docker run --rm` | Start a container and delete it when it finishes |
| `-v "$PWD":/src:ro` | Mount this folder at `/src`, **read-only** |
| `-w /tmp` | Work in `/tmp` inside the container, so the compiled `vv` never lands in your folder |
| `-e DEMO_ROOT=/src` | Tells the tests where the variable files are (step 7 only) |
| `rust:1-slim` | The official Rust image (Debian slim) |
| `sh -c '…'` | Run the quoted commands inside the container |
| `rustc --edition 2021 -O … -o vv` | Compile the validator, optimised, to `vv`. No Cargo and no dependencies are needed |
| `./vv <folder>` | Validate one folder of `<stage>.yml` files. Exit code 0 means pass, 1 means a rule failed, 2 means the input couldn't be read |

## On Windows PowerShell

Use `${PWD}` inside the quotes, and a backtick (`` ` ``) to continue a line. The single-quoted
part stays the same.

```powershell
docker run --rm -v "${PWD}:/src:ro" -w /tmp rust:1-slim sh -c `
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && ./vv /src/pipelines/program4/vars'
echo "exit code: $LASTEXITCODE"
```

In WSL, run the Linux commands from a folder inside WSL, such as `~/Rattle-language`.
Mounting a folder under `/mnt/c/...` works too, but it is slower.

## If something goes wrong

| Symptom | Fix |
|---|---|
| `Cannot connect to the Docker daemon` | Start Docker Desktop, or on Linux run `sudo systemctl start docker` |
| `permission denied … docker.sock` (Linux) | Add yourself to the `docker` group: `sudo usermod -aG docker $USER`, then log out and in |
| ``error: couldn't find file `/src/rust-dialect/validate_vars.rs` `` | You are not in the repo root: `cd Rattle-language` first |
| `pipelines/program4/vars: no <stage>.yml files found` (exit code 2) | Same cause, or the folder name is misspelled |
| The first run is slow | Docker is downloading the image, which happens once (see step 3) |

## Recorded run

This is the full transcript of the commands above, run from the repo root on 2026-12-20 on
Linux (WSL2) with Docker 29.5.0. Each command is followed by its output and its exit code.

```text
$ docker --version
Docker version 29.5.0, build 98f1464
exit code: 0

$ docker pull rust:1-slim          # last two lines shown
Status: Image is up to date for rust:1-slim
docker.io/library/rust:1-slim
exit code: 0

$ docker run --rm rust:1-slim rustc --version
rustc 1.100.1 (20ddd0171 2026-11-25)
exit code: 0

$ docker run --rm -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && ./vv /src/pipelines/program4/vars'
PASS  /src/pipelines/program4/vars (8 stages × 25 variables = 200 checked)
      plan  prod-01  replicas 3 (2..4)  peak CPU 4000 m  LogLevel Warning
      plan  prod-02  replicas 5 (3..7)  peak CPU 14000 m  LogLevel Warning
      plan  prod-03  replicas 5 (4..12)  peak CPU 12000 m  LogLevel Warning
      plan  prod-04  replicas 6 (4..8)  peak CPU 8000 m  LogLevel Warning
exit code: 0

$ docker run --rm -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O /src/rust-dialect/validate_vars.rs -o vv && for d in /src/pipelines/program4/samples/*; do ./vv $d; echo "  exit=$?"; done'
FAIL  /src/pipelines/program4/samples/debug-in-prod: prod-02.yml: V4 LogLevel is Debug in production
  exit=1
FAIL  /src/pipelines/program4/samples/drift: prod-03.yml: V1 missing CacheTtlSeconds
  exit=1
FAIL  /src/pipelines/program4/samples/env-bleed: prod-01.yml: V5 ApiBaseUrl https://api.stage.demo.example does not point at prod-01
  exit=1
FAIL  /src/pipelines/program4/samples/scaling: prod-04.yml: V3 ReplicaCount 30 is outside MinReplicas..MaxReplicas (4..8)
  exit=1
FAIL  /src/pipelines/program4/samples/secret-plaintext: test.yml: V2 DbPassword holds a plain value; use a $(...) secret reference
  exit=1
exit code: 0     # the loop's own code; each sample's code is its exit= line

$ docker run --rm -e DEMO_ROOT=/src -v "$PWD":/src:ro -w /tmp rust:1-slim sh -c \
  'rustc --edition 2021 -O --test /src/rust-dialect/validate_vars.rs -o t && ./t'

running 15 tests
test tests::beta_in_prod_is_v4 ... ok
test tests::debug_in_prod_is_v4_but_fine_in_dev ... ok
test tests::check_scaling_contract_holds_for_every_u8_input ... ok
test tests::good_set_passes_with_200_values ... ok
test tests::global_stage_with_sovereign_connection_is_v5 ... ok
test tests::extra_variable_is_v1 ... ok
test tests::max_above_20_is_v3 ... ok
test tests::hygiene_contract_holds_for_all_8_inputs ... ok
test tests::peak_cpu_stays_in_range_under_its_requires ... ok
test tests::missing_variable_is_v1 ... ok
test tests::reference_shapes ... ok
test tests::plaintext_secret_is_v2 ... ok
test tests::replicas_above_max_is_v3 ... ok
test tests::sovereign_stage_on_global_domain_is_v5 ... ok
test tests::stage_url_in_prod_is_v5 ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

exit code: 0
```

## Results: all six inputs

| Input | Rule hit | Exit code |
|---|---|---|
| `vars/` (good set) | none: PASS, 200 values checked | 0 |
| `samples/drift` | V1: PROD-03 is missing a variable | 1 |
| `samples/secret-plaintext` | V2: TEST holds a password value | 1 |
| `samples/scaling` | V3: PROD-04 has 30 replicas, max 8 | 1 |
| `samples/debug-in-prod` | V4: PROD-02 logs at Debug | 1 |
| `samples/env-bleed` | V5: PROD-01 points at the STAGE API | 1 |
| Unit tests | 15 passed, 0 failed | 0 |

Exit code 1 is what lets the check stop an agent: put the validator in a CI step before the
release is queued, and a broken variable set fails the step.


[Back to the README](../README.md)
