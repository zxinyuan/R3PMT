# R3PMT

This repository contains the implementation of R3PMT and the garbled-circuit
baseline used in the evaluation.

```
.
├── R3PMT/         Our protocol (Rust)
└── GC_baseline/   Maliciously secure 2PC baseline on emp-agmpc (C++)
```

---

## 1. Requirements

| | R3PMT | GC_baseline |
|---|---|---|
| OS | Linux (x86_64) or macOS | Linux (x86_64 with AES-NI and RDSEED) or macOS |
| Toolchain | Rust 1.88.0 (selected automatically by `rust-toolchain.toml` through `rustup`) | CMake ≥ 3.10, a C++11 compiler, OpenSSL dev headers, `git` |

On Ubuntu 22.04:

```sh
sudo apt-get install -y build-essential cmake git libssl-dev ca-certificates
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # if rustup is missing
```

---

## 2. R3PMT

### 2.1 Build

```sh
cd R3PMT
cargo build --release
```

### 2.2 Tests

For standalone session:

```sh
cargo test --release
```

For the distributed monitoring:

```sh
cargo test --release --manifest-path src/exact/benchmark/Cargo.toml
```

### 2.3 Single-interaction measurements (latency, storage, communication)

The `r3pmt` binary runs the Scribe and Lookout roles as two threads in one
process. They talk over TCP on `127.0.0.1:7878`. Every invocation samples a
fresh set, query, threshold key shares and proof randomness.

```text
./target/release/r3pmt exact [degree] [in_set] --pok <true|false> --round1 <true|false>
```

| Argument | Values | Default | Meaning |
|---|---|---|---|
| `degree` | `1..16383` | `1000` | Size of the Scribe's set. The ciphertext has `degree + 1` coefficients. |
| `in_set` | `true`/`false` | `true` | Whether the Lookout's query is in the set (match) or is an independent random element (no match). |
| `--pok` | `true`/`false` | `true` | Turn the Scribe's initial coefficient proof of knowledge and its later OR proofs on or off. |
| `--round1` | `true`/`false` | `true` | `true` measures deployment only. `false` measures one complete report interaction. |

Positional arguments must come before the flags. Both flags need an explicit
value.

**Deployment** (encrypted polynomial plus initial PoK):

```sh
./target/release/r3pmt exact 1000 true --pok true --round1 true
```

This reports *Deployment Latency* (polynomial construction, encryption, proof
generation, local storage; no networking), *Ciphertext Storage*, *Proof
Storage* and *Total Storage*.

**Report interaction** (Lookout proof, Scribe verification, update and
disjunction proof):

```sh
./target/release/r3pmt exact 1000 true  --pok true --round1 false   # matching report
./target/release/r3pmt exact 1000 false --pok true --round1 false   # non-matching report
```

This reports:

- *Interaction Latency*: from the start of the Lookout's computation to the end
  of the Scribe's storage update.
- *Lookout Send*: the Lookout's ciphertexts, its Sigma–Bulletproof and
  framing.
- *New Storage*: the new ciphertext plus the disjunction proof.
- *Communication*: Lookout Send plus the next Scribe payload.

Pass `--pok false` to measure the variant without the Scribe's proofs. The
Lookout's proof is always generated and verified.

---

## 3. GC_baseline

A maliciously secure two-party computation of the same report-matching
functionality, using emp-agmpc authenticated garbling. Per report, the circuit
checks the lookout's element against the scribe's set and the
AES-encrypted match history, checks the lookout's SHA-256 key commitment, and
outputs the result and the new history entry to the scribe only.

### 3.1 Build

```sh
cd GC_baseline
scripts/setup_deps.sh          # fetches and builds pinned emp-tool / emp-ot / emp-agmpc into deps/local (no sudo)
cmake -S . -B build -DCMAKE_PREFIX_PATH="$PWD/deps/local" -DCMAKE_BUILD_TYPE=Release
cmake --build build -j"$(nproc)"
```

Alternatively, use Docker for a fully pinned build. The image build also runs
both demos:

```sh
docker build -t gc2pc .
```

The pinned dependency versions are listed in `NOTICE.md`.

### 3.2 End-to-end run and measurement

```sh
tests/run_demo.sh --variant set   --size 1000 --history-size 16   # explicit set of 1000 elements
```

| Option | Default | Meaning |
|---|---|---|
| `--variant` | `set` | `set`: `size` explicit 128-bit elements. |
| `--size` | `16` | Set size. |
| `--history-size` | `16` | Match-history capacity. |
| `--build-dir` | `build` | Location of the compiled binaries. |
