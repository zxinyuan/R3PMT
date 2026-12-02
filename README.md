# R3PMT: Artifact for Anonymous Submission

This repository contains the implementation of R3PMT and the garbled-circuit
baseline used in the evaluation.

```
.
├── R3PMT/         Our protocol (Rust)
└── GC_baseline/   Maliciously secure 2PC baseline on emp-agmpc (C++)
```

Both are research prototypes. They have not been audited and must not be used in
production.

---

## 1. Requirements

| | R3PMT | GC_baseline |
|---|---|---|
| OS | Linux (x86_64) or macOS | Linux (x86_64 with AES-NI and RDSEED) or macOS |
| Toolchain | Rust 1.88.0 (selected automatically by `rust-toolchain.toml` through `rustup`) | CMake ≥ 3.10, a C++11 compiler, OpenSSL dev headers, `git` |
| Network | crates.io for the first build | GitHub for the first dependency fetch |

On Ubuntu 22.04:

```sh
sudo apt-get install -y build-essential cmake git libssl-dev ca-certificates
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh   # if rustup is missing
```

All timings in the paper come from **release builds**. When reporting numbers,
record the CPU model and the build flags described below.

---

## 2. R3PMT

### 2.1 Build

```sh
cd R3PMT
cargo build --release
```

Release builds use fat LTO and one codegen unit. `.cargo/config.toml` compiles
with `-C target-cpu=native`, which speeds up curve arithmetic by about 10–16% on
our machines. The binary then only runs on CPUs with the same instruction-set
extensions. For a portable build, use `RUSTFLAGS="" cargo build --release`.

### 2.2 Tests

```sh
cargo test --release
```

The tests produce and check real proofs and run loopback TCP sessions. Tests
for the distributed harness (Section 2.5) are run separately:

```sh
cargo test --release --manifest-path src/exact/benchmark/Cargo.toml
```

### 2.3 Single-interaction measurements (latency, storage, communication)

The `r3pmt` binary runs the Target and Monitor roles as two threads in one
process. They talk over TCP on `127.0.0.1:7878`. Every invocation samples a
fresh set, query, threshold key shares and proof randomness.

```text
./target/release/r3pmt exact [degree] [in_set] --pok <true|false> --round1 <true|false>
```

| Argument | Values | Default | Meaning |
|---|---|---|---|
| `degree` | `1..16383` | `1000` | Size of the Target's set. The ciphertext has `degree + 1` coefficients. |
| `in_set` | `true`/`false` | `true` | Whether the Monitor's query is in the set (match) or is an independent random element (no match). |
| `--pok` | `true`/`false` | `true` | Turn the Target's initial coefficient proof of knowledge and its later OR proofs on or off. |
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

**Report interaction** (Monitor proof, Target verification, update and
disjunction proof):

```sh
./target/release/r3pmt exact 1000 true  --pok true --round1 false   # matching report
./target/release/r3pmt exact 1000 false --pok true --round1 false   # non-matching report
```

This reports:

- *Interaction Latency*: from the start of the Monitor's computation to the end
  of the Target's storage update.
- *Monitor Send*: the Monitor's ciphertexts, its Sigma–Bulletproof and
  framing.
- *New Storage*: the new ciphertext plus the disjunction proof.
- *Communication*: Monitor Send plus the next Target payload.

Pass `--pok false` to measure the variant without the Target's proofs. The
Monitor's proof is always generated and verified.

Units: durations are in seconds and sizes in decimal MB (1 MB = 10^6 bytes),
printed to four significant digits. The first proof of a given dimension builds
the public Bulletproof generators. That setup time is included in the reported
latency and printed separately as *Public Generator Cache* activity.

**Sweep over set sizes** (as in the paper's single-interaction figures):

```sh
for d in 100 1000 5000 10000 16383; do
  for r in true false; do
    ./target/release/r3pmt exact $d true --pok true --round1 $r
  done
done
```

### 2.4 Proof microbenchmark

This benchmark times each proof operation in isolation, without TCP. It
separates cold (generator setup) and warm runs.

```sh
cargo test --release exact::benchmarks -- --ignored --nocapture --test-threads=1
EXACT_BENCH_LARGE=1 cargo test --release exact::benchmarks -- --ignored --nocapture --test-threads=1   # adds 1000 roots
```

### 2.5 Multi-monitor / multi-set throughput benchmark

`src/exact/benchmark` builds `exact-bench`, a separate binary that runs one
Target server and one or more Monitor load agents as separate processes. These
can be on separate hosts. The parameters are the set size `S`, the number of
sets `N`, the monitors per set `M`, and the number of client hosts (agents)
`K`.

```sh
cargo build --release --manifest-path src/exact/benchmark/Cargo.toml
BIN=src/exact/benchmark/target/release/exact-bench
```

For a heterogeneous cluster, build a portable binary with
`RUSTFLAGS='-C target-cpu=x86-64'`.

**Steps** (example: S=1000, N=10, M=5, K=2):

```sh
# 1. Generate the per-set Monitor key shares (secret) and their public keys.
$BIN keygen --num-sets 10 --key-file monitor.key --public-keys public.json

# 2. Start the Target.
$BIN target-server --bind 0.0.0.0:50051 \
  --set-size 1000 --num-sets 10 --monitors-per-set 5 \
  --client-nodes 2 --worker-threads 12 \
  --public-keys public.json --output target.json \
  [--rounds-per-monitor 1 --warmup-seconds 0]   # finite batch; omit for a timed run

# 3. Start one load agent per client host, with agent IDs 0..K-1.
#    Each host needs a copy of monitor.key.
$BIN monitor-load --target <target-host>:50051 --agent-id 0 \
  --key-file monitor.key --client-workers 8 --output agent0.json
$BIN monitor-load --target <target-host>:50051 --agent-id 1 \
  --key-file monitor.key --client-workers 8 --output agent1.json
```

The Target creates exactly `N` encrypted sets. All `N·M` Monitors verify the
initial PoK before a shared start barrier. Then every Monitor submits reports
with `--pok true --round1 false` semantics. Reports for the same set are
serialized. Reports for different sets run concurrently.

- With `--rounds-per-monitor R --warmup-seconds 0`, each Monitor completes
  exactly `R` reports (finite batches require zero warm-up and closed-loop mode).
- Without it, the run is timed: warm-up for `--warmup-seconds` (default 5),
  then measurement for `--duration-seconds` (default 30).
- `--workload` chooses `fresh`, `nonmatch`, `repeated`, `shared` or `mixed`
  (the default).
- `--mode open-loop --offered-rate X` fixes the arrival rate.

`target.json` contains the Target-side latency summary
(`reporting.latency.mean_s` and percentiles, measured from admission to
committed update), throughput, queueing and resource samples. Each
`agentK.json` contains the matching client-side view per Monitor
(`monitors[*].histograms`, from scheduled arrival to verified acknowledgement). Run `$BIN --help` to list
all options.

To run on one machine, start the Target and the agents in separate terminals
and use `--target 127.0.0.1:50051`.

---

## 3. GC_baseline

A maliciously secure two-party computation of the same report-matching
functionality, using emp-agmpc authenticated garbling. Per report, the circuit
checks the client's element against the server's set (or Bloom filter) and the
AES-encrypted match history, checks the client's SHA-256 key commitment, and
outputs the result and the new history entry to the server only.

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

`tests/run_demo.sh` generates a circuit for the chosen shape. It then runs the
server and client as two local processes for five reports:

1. genesis
2. a match in the set or filter
3. a match found only through the history
4. a wrong-key rejection
5. a true negative

It checks every output and prints the **total latency** and **total
communication** (bytes sent by both parties) over the five reports.
Communication depends only on the circuit shape, so it is the same for every
report.

```sh
tests/run_demo.sh --variant set   --size 1000 --history-size 16   # explicit set of 1000 elements
tests/run_demo.sh --variant bloom --size 4096 --history-size 16   # 4096-bit Bloom filter, ~50% full, k = 10
```

| Option | Default | Meaning |
|---|---|---|
| `--variant` | `set` | `set`: `size` explicit 128-bit elements. `bloom`: a `size`-bit Bloom filter, rounded up to a power of two. |
| `--size` | `16` | Set size or filter length. |
| `--history-size` | `16` | Match-history capacity. |
| `--build-dir` | `build` | Location of the compiled binaries. |

To get per-report figures, divide the printed totals by 5. Sweep `--size` to
reproduce the baseline curves.

### 3.3 Running the roles manually

```sh
scripts/build_circuit.sh build set 1000 16      # writes build/circuits/gc2pc.txt and .meta
M=build/circuits/gc2pc.txt.meta
build/bin/gc2pc_admin state.txt init "$(grep ^variant= $M | cut -d= -f2)" \
                                     "$(grep ^size= $M | cut -d= -f2)" \
                                     "$(grep ^history_size= $M | cut -d= -f2)"
build/bin/gc2pc_admin state.txt add-set <32-hex-char element>

build/bin/gc2pc_server 12345 build/circuits/gc2pc.txt state.txt                     # terminal 1
build/bin/gc2pc_client 12345 build/circuits/gc2pc.txt client.key <element>          # terminal 2
```

Each party prints its `comm_bytes`. The server also prints `result` and
`key_ok`.

---

## 4. Mapping to the paper

| Paper measurement | Command |
|---|---|
| R3PMT deployment latency and storage vs. set size | §2.3, `--round1 true` |
| R3PMT per-report latency and communication (match / no match) | §2.3, `--round1 false`, `in_set` true / false |
| Effect of the Target's PoK | §2.3, `--pok true` vs. `--pok false` |
| Proof-generation and verification costs | §2.4 |
| Multi-set / multi-monitor latency and throughput | §2.5 |
| GC baseline latency and communication | §3.2 |

## 5. License

See `LICENSE` in each subdirectory. Third-party dependencies are fetched at build
time under their own licenses.
