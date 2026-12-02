# Third-party dependencies

`scripts/setup_deps.sh` downloads and builds the following dependencies into
`deps/`, which is not part of this repository.

| Dependency | Repository | Pinned version | License |
|---|---|---|---|
| emp-tool  | https://github.com/emp-toolkit/emp-tool  | tag `0.3.0` (commit `11093a7d2160e7e7a4dcae3ffd9e6935bf2b8c1c`) | Apache-2.0 / MIT |
| emp-ot    | https://github.com/emp-toolkit/emp-ot    | tag `0.3.0` (commit `52b32c8371c09c1567e3d650c0f0adfbb229a270`) | Apache-2.0 / MIT |
| emp-agmpc | https://github.com/emp-toolkit/emp-agmpc | commit `39fd6e2e0e8259afe03b1d48bcd6ae6e70095267` | MIT |

The `main` branches of emp-tool/emp-ot are an incompatible rewrite that
emp-agmpc does not support, so these exact versions are required.
