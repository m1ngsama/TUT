# Contributing to TUT

Thank you for helping improve TUT. The project values small, reviewable changes
with explicit behavior and resource bounds.

Before proposing a feature, read the [project principles](docs/PROJECT.md).
Features should improve terminal reading directly, compose cleanly with Unix
tools, and preserve input and signal responsiveness.

## Development environment

TUT is currently developed and tested on Linux and macOS. The minimum supported
Rust version is recorded as `rust-version` in `Cargo.toml`; `rust-toolchain.toml`
pins the current development toolchain.

Clone the repository and run:

```sh
cargo test --all-targets --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo fmt --all -- --check
```

Audit the locked dependency graph with the same `cargo-audit` release used by
CI:

```sh
cargo install cargo-audit --locked --version '=0.22.2'
cargo audit --file Cargo.lock
```

CI runs this RustSec vulnerability check for every pull request and main-branch
push. Maintainers can also start it manually. Informational warnings remain
visible for review but do not fail the gate.

Before requesting review, also run the release and distribution checks when the
change can affect arithmetic, packaging, installation, or terminal behavior:

```sh
RUSTFLAGS='-C overflow-checks=on' cargo test --release --all-targets --locked
make distcheck
```

To verify the minimum supported compiler when it is installed:

```sh
cargo +1.88.0 clippy --all-targets --all-features --locked -- -D warnings
cargo +1.88.0 test --all-targets --locked
```

## CI and release checks

Every pull request and push to `main` runs tests on Ubuntu and an Intel
Mac. The macOS job exercises real pseudo-terminals, signals, and file
aliases. Ubuntu also checks the minimum Rust version, release builds with
overflow checks, resource bounds, and the source package.

Open release pull requests from a branch named `release/<version>`, such
as `release/0.1.0`. These pull requests run the same tests on an Apple
silicon Mac as well. Wait for both Mac jobs to pass before tagging.

To test both Mac architectures and Ubuntu on a branch, select **Run
workflow** in [CI](https://github.com/m1ngsama/TUT/actions/workflows/ci.yml).
For a fresh dependency check, use the
[security audit](https://github.com/m1ngsama/TUT/actions/workflows/security-audit.yml).
Manual runs do not cancel automatic checks on the same branch.

## Change requirements

- Preserve public CLI, key, exit-status, environment, and documented-limit
  behavior unless the change explicitly updates that contract.
- Add deterministic tests for externally visible behavior and regression fixes.
- Use real PTY tests for terminal lifecycle, signals, job control, or controlling
  terminal behavior; mocks alone are not sufficient for those interfaces.
- Give every new retained structure and long-running operation an explicit
  memory/work bound and cancellation story.
- Keep partial render, navigation, index, and search results private until they
  are complete and validated.
- Update `README.md`, `docs/tut.1`, and `CHANGELOG.md` when their documented
  behavior changes.
- Avoid timing assertions when exact counters, state transitions, or bounded
  test drivers can prove the property instead.

Do not commit build output, temporary worktrees, generated release archives, or
local session logs.

## Reporting problems

Use the [issue tracker](https://github.com/m1ngsama/TUT/issues) for reproducible
bugs and focused feature proposals. Include the TUT version, operating system,
terminal, input type (path or standard input), and the smallest safe reproducer.

Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).
