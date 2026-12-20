# Absoluta |A|

Linguagem de programação autoral, construída em Rust, voltada a expressar intenções com uma sintaxe simples, um núcleo determinístico e, no futuro, automação de dados e IA explícita sob controle do usuário.

## Estado de desenvolvimento

Protótipo em desenvolvimento — versão dos crates 0.1.0, especificação 0.1-draft, baseline 4.0.

- F0 e F1 concluídas.
- F2: lexer, AST, parser, recuperação de erros e lowering implementados e verificados; encerramento formal em andamento.
- 98 testes automatizados em debug aprovados em Windows, sem falhas ou avisos do Clippy.
- F3: resolução de nomes, verificação de tipos e execução real ainda pendentes.

**Absoluta ainda não executa programas.** O comando check atual verifica apenas a sintaxe.

## Exemplo da linguagem

```abs
nome = "Gabriel"
total = 10 + 5

show nome
show total
```

A forma `show(nome)` também é reconhecida. Além disso, `show 10 + 10` e `show(10 + 10)` são expressões de chamada equivalentes no lowering. A regra de criação/atualização com `=` será executada a partir da F3. Funções simples e blocos indentados são alvos S2.

A saída pretendida deste programa, após a F3, será Gabriel e 15, em linhas separadas.

## Experimentar o frontend

Com Rust instalado, a toolchain fixada pelo projeto será selecionada por rustup. Execute a partir da raiz do repositório:

```powershell
cargo run --quiet -p absoluta-cli -- --help
cargo run --quiet -p absoluta-cli -- --version
cargo run --quiet -p absoluta-cli -- source examples/core/hello.abs
cargo run --quiet -p absoluta-cli -- tokens examples/core/hello.abs
cargo run --quiet -p absoluta-cli -- ast examples/core/hello.abs
cargo run --quiet -p absoluta-cli -- lowered examples/core/hello.abs
cargo run --quiet -p absoluta-cli -- check examples/core/hello.abs
```

Os comandos de inspeção são destinados ao desenvolvimento. `check` exibe `Syntax OK (syntax only)` para uma fonte sintaticamente válida; não a avalia nem verifica tipos ou nomes.

## Arquitetura

```text
crates/
  absoluta-core/   # Fonte, diagnósticos, lexer, parser e lowering
  absoluta-cli/    # Argumentos, filesystem, renderização e testes CLI
examples/
  core/            # Programas de exemplo
docs/
  PROJETO_FINAL_ABSOLUTA.md
  STATE.md
  adr/
```

## Testes e qualidade

```powershell
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Ambiente verificado: Windows x86_64 MSVC. Validação multiplataforma e execução de programas ainda não comprovadas.

## Documentação

- [Plano mestre](docs/PROJETO_FINAL_ABSOLUTA.md)
- [Estado de desenvolvimento](docs/STATE.md)

## Tecnologias

- Rust — Edition 2024, toolchain 1.100.1.
- Cargo — workspace, resolver 3.
- Git.

## Autor

Gabriel José de Almeida, com assistência de IA.
