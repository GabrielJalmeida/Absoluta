<p align="center">
  <img src="docs/media/absoluta-banner.webp" alt="Absoluta — titanium and gold emblem" width="100%">
</p>

<h1 align="center">Absoluta</h1>

<p align="center"><strong>Write your intent. Stay in control.</strong></p>
<p align="center">A programming language for automation, data and AI.</p>

<p align="center">
  <a href="https://github.com/GabrielJalmeida/Absoluta/releases/tag/v0.1.0-pre-alpha.1"><img src="https://img.shields.io/badge/release-0.1.0%20pre--alpha-B98A3D?style=flat-square" alt="0.1.0 pre-alpha"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/built%20with-Rust-414A53?style=flat-square" alt="Built with Rust"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-414A53?style=flat-square" alt="MIT OR Apache-2.0"></a>
  <a href="https://github.com/GabrielJalmeida/Absoluta/actions/workflows/ci.yml"><img src="https://github.com/GabrielJalmeida/Absoluta/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
</p>

<p align="center"><a href="https://github.com/GabrielJalmeida/Absoluta/releases/tag/v0.1.0-pre-alpha.1">Download</a> · <a href="https://absoluta-manual.vercel.app/">Documentation</a> · <a href="#getting-started">Quickstart</a> · <a href="#roadmap">Roadmap</a></p>
<p align="center"><strong>English</strong> · <a href="README.pt-BR.md">Português (Brasil)</a></p>

Programming should put the developer in command. Absoluta begins with a statically checked core, makes external effects explicit, and brings data and AI operations into the language itself.

> [!NOTE]
> **0.1.0 · pre-alpha.** The core, data processing, simulation and AI integration are implemented. Real filesystem and AI effects are experimental. Absoluta is not a sandbox, a production-ready service or a complete backend language; its specification may evolve.

| Readable by design | Built on Rust | Explicit authority |
|---|---|---|
| Static types, clear intent and useful diagnostics. | Ownership and memory safety in safe Rust, with no mandatory Rust garbage collector. | Inspect and simulate before granting real effects. |

## Getting started

Download the [0.1.0 pre-alpha.1 public release](https://github.com/GabrielJalmeida/Absoluta/releases/tag/v0.1.0-pre-alpha.1) for Windows or Linux (x86_64), or follow the [installation guide](docs/INSTALL.md). Choose Standard for ordinary use or Experimental to test real effects. Verify the SHA-256 of your download. Rust is not required to run the distributed binaries.

Create `hello.abs`:

```abs
show "Hello, World!"
```

Run with the installed executable:

```sh
absoluta hello.abs
absoluta check hello.abs
```

From a checkout of the repository, with Rust/rustup and the toolchain specified in `rust-toolchain.toml` available:

```powershell
cargo fetch --locked
cargo build -p absoluta-cli --release --locked --offline
.\target\release\absoluta.exe hello.abs
```

On Linux, run `./target/release/absoluta hello.abs`. To install the CLI locally on your PATH with Cargo, run `cargo install --path crates/absoluta-cli --locked`. The commands below assume the CLI is on your PATH; otherwise, use the path to the built executable. No AI model is needed to run an ordinary program.

## From intent to execution

![Absoluta program and illustrative terminal output: 20, 40, 60 and Check OK.](docs/media/absoluta-execution.webp)

Copyable example:

```abs
fn multiply(a, b):
    return a * b

numbers = [10, 20, 30]
for number in numbers:
    show multiply(number, 2)
```

- Scalar types: `int`, `float`, `text`, and `bool`; homogeneous lists, simple functions, and explicit signatures.
- Static type inference, variables with fixed types, lexical scope, control flow, string interpolation, input, and output.
- Pre-execution analysis, diagnostics, and resource budgets. AI and external services are not deterministic.

## Data is a first-class concern

The following examples retain the Portuguese sample column names and paths used in the project.

```abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    int idade
    bool ativo

ativos = filter clientes where ativo == true
show ativos
total = len(ativos)
show "Active customers: {total}"
save ativos to: "saida/ativos.json"
```

Typed CSV and JSON, restricted XLSX reading, and conversion to CSV/JSON are supported. Text identifiers such as `0001` remain text. XLSX writing and formula evaluation are not supported; general Excel compatibility is not guaranteed.

Don't know the document's columns?

```abs
inspect clientes from: "entrada/clientes.xlsx"
show clientes sheets

inspect clientes from: "entrada/clientes.xlsx" sheet: "Clientes"
show clientes columns
show clientes
```

The result of `inspect` is an exploratory document (not a typed table), with a bounded preview. Inspection does not modify the user's file.

Try the examples without accessing real files:

```powershell
absoluta simulate examples/data/csv_simulation.abs --with examples/simulations/clientes.toml
absoluta simulate examples/data/document_inspection.abs --with examples/simulations/inspecao.toml
```

## Intelligence with boundaries

```abs
read chamados from: "entrada/chamados.csv" columns:
    text id
    text texto

classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
show classificados
save classificados to: "saida/classificados.csv"
```

Simulate responses with reproducible fixtures, without installing models, providing credentials, or making network requests:

```powershell
absoluta simulate examples/data/ai_classify_simulation.abs --with examples/simulations/chamados-ai.toml
```

Select a provider (personal configuration; no download or inference request):

```powershell
absoluta list ai
absoluta set ai local
absoluta set ai gemini --model gemini-3.1-flash-lite
absoluta show ai
```

| Profile | Default model | Real execution requirements |
|---|---|---|
| local | qwen3:4b-instruct | Trusted local Ollama server and a previously installed model |
| gemini | gemini-3.1-flash-lite | `GEMINI_API_KEY`, access, and consent for remote requests |
| openai | gpt-5.4-mini | `OPENAI_API_KEY`, access, and consent for remote requests |
| custom | User-selected | Chat Completions- and JSON-compatible endpoint/model |

Advanced configuration: `absoluta set ai custom --model MODEL --url URL --key-env VARIABLE_NAME`. See the [custom profile restrictions](docs/F5_5C_CUSTOM.md). No models are bundled with the language; availability, quality, cost, and compatibility vary. Do not put API keys in source code, command-line arguments, or Git. Selecting a provider does not authorize execution, and providers are never switched automatically.

## Experimental execution with real effects

Explicitly enable the feature at build time:

```powershell
cargo build -p absoluta-cli --features experimental-files --release --locked --offline
```

Use the newly built executable, not an older installation. Prepare a disposable project containing `projeto/programa.abs`, `entrada` and `saida` directories, and synthetic input data appropriate for your program:

```powershell
.\target\release\absoluta.exe files init projeto/programa.abs
.\target\release\absoluta.exe projeto/programa.abs -r entrada -w saida
.\target\release\absoluta.exe files status projeto/programa.abs
```

Data paths are relative to the source file. Files are created without overwriting existing destinations; inspect requires read access, not write access. The filesystem journal records operations; it does not provide rollback or a complete AI audit trail. For the classification example, after selecting the local profile and preparing Ollama and its model, add `--ai local` to the execution command above. For cloud providers, select the profile and grant its corresponding `--ai` option **only if you accept transmission of the text and possible charges**. An optional policy restricts authority; it does not grant it.

Use only test data and trusted projects: experimental execution is not a sandbox or protection against all attacks. See the [F5 contract](docs/F5_ACEITE.md) and [AI policy](docs/F5_5C_OPENAI.md).

## Tools

| Command | Purpose |
|---|---|
| `absoluta program.abs` / `absoluta run program.abs` | Run a program |
| `absoluta check program.abs` | Check types and effect requirements without executing, even for experimental filesystem and AI programs |
| `absoluta simulate program.abs --with fixture.toml` | Simulate effects |
| `absoluta check program.abs --format json` | Structured diagnostics and potential effect requirements |
| `absoluta --help` / `absoluta --version` | Commands and version |
| `absoluta tokens program.abs` / `ast` / `lowered` | Developer inspection |

## Engineering, measured

F5 passed CI #55 (commit `637cbe4`) on Windows and Linux. F5.6 evidence: 1,075/1,139 active standard/experimental tests on Windows and 1,076/1,140 on Linux, with zero failures (the Windows symlink test was validated separately). The dependency audit reported no blocking advisories at that gate.

XLSX reading has undergone measured optimizations. F5.7 reduced median isolated OpenAI codec preparation time by 39.53% on Windows and 46.86% on Linux, without claiming faster inference.

**Historical XLSX → CSV comparison — 10,000 rows**

![Median time: Absoluta 117.816 ms; Calamine 99.500 ms; OpenPyXL 606.981 ms; Pandas/OpenPyXL 1,065.076 ms.](docs/media/absoluta-time-en.webp)

![Sampled RSS: Absoluta 9.75 MiB; Calamine 22.83 MiB; OpenPyXL 44.11 MiB; Pandas/OpenPyXL 87.94 MiB.](docs/media/absoluta-memory-en.webp)

| Implementation | Median (ms) | Sampled RSS (MiB) |
|---|---:|---:|
| **Absoluta** | **117.816** | **9.75** |
| Calamine | 99.500 | 22.83 |
| OpenPyXL | 606.981 | 44.11 |
| Pandas/OpenPyXL | 1,065.076 | 87.94 |

In this scenario, Absoluta used about **57% less sampled RSS than Calamine**, while taking 18.41% longer. RSS was sampled in a separate process-tree pass, not an exact peak measurement. The implementations do not share identical security contracts.

| Foundation | Windows validation (commit d89a648) | Failures |
|---|---|---|
| **Rust** — core and CLI | **4,704** passing test executions (debug/release, standard/experimental and PoC; not unique tests) | **0** failures; 6 ignored |

**No universal performance leadership is claimed.** Results depend on the corpus, guarantees, versions, and machine; isolated benchmarks and end-to-end CLI timings are not interchangeable.

- [Historical comparison and protocol](docs/F4d_6E_COMPARATIVO.md)
- [Data milestone acceptance](docs/F4d_ACEITE.md)
- [AI and performance results and limitations](docs/F5_ACEITE.md)

Earlier real Qwen evaluation (Python E07 proof of concept) achieved macro-F1 of 0.957 on 120 examples. Gemini completed only a four-case smoke test. Real Rust adapters, OpenAI, and custom providers still require broader empirical qualification; CI uses synthetic transports.

## Architecture and contributions

```text
.abs → Lexer → Parser → Lowering → Resolver → Checker → Interpreter
                                                         │
                                 explicit capabilities → RuntimeHost
```

- `crates/absoluta-core`: analysis, types, execution, and codecs.
- `crates/absoluta-cli`: CLI, host, configuration, authorization, and experimental adapters.
- `examples/`: programs and simulated environments; `docs/`: contracts, decisions, and evidence.
- `tooling/`: prototypes, evaluations, benchmarks, and VS Code file recognition.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo test --workspace --features absoluta-cli/experimental-files --release --locked --offline
```

## Roadmap

| F0–F5 · Implemented | F6 · In progress | Long-term goal |
|---|---|---|
| Foundations, execution, data, simulation and experimental AI. | Developer tooling, experimental local HTTP, typed APIs, host-only persistence and scoped authorization probes; real authentication and operations remain planned. | A real ERP built with Absoluta to validate a practical ecosystem. |

The source repository includes experimental local HTTP, typed domain contracts and CRUD, host-only PostgreSQL persistence, and a trusted-host scoped authorization probe (F6c–F6f.4). F6f.5 is the conditional experimental review gate. The legacy HTTP fixture is unauthenticated; no production authentication, RLS, TLS, public API or deployment is implied. The public pre-alpha release is unchanged. See the [backend roadmap](docs/ROADMAP_BACKEND.md) and [security review gate (PT-BR)](docs/backend/F6F_5_FINAL_GATE_REVIEW.md).

[Online documentation (EN / PT-BR)](https://absoluta-manual.vercel.app/) · [HTML source](docs/ABSOLUTA_MANUAL.html) · [Project status and history](docs/STATE.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

## License

Copyright © 2026 Gabriel José de Almeida. Absoluta's own code and documentation are licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Third-party components and their respective licenses and notices are not relicensed.
