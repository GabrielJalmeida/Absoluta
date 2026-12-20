# ABSOLUTA — Estado de desenvolvimento

Data: 19/12/2026
Baseline: 4.0
Spec: 0.1-draft
Branch: master
Último commit confirmado: 736427d
Fase: F1 concluída
Próxima fase: F2 — Prototipagem e frontend

## Marco alcançado

S0 — Fundação verificável.

## F0 — Fundação [CONCLUÍDA]

- Workspace com dois crates.
- Rust e Cargo 1.100.1.
- Rust Edition 2024.
- Cargo resolver 3.
- Toolchain fixada.
- Git inicializado.
- Documentação mestre incorporada.
- Primeiro commit: be15af1.

## F1.1 — CLI [CONCLUÍDA]

- Leitura de argumentos com args_os().
- Comandos --help e --version.
- Identificação das versões CLI e Core.
- Tratamento de argumentos inválidos.
- Separação de stdout e stderr.
- Códigos de saída.
- Commit: 3e1ce66.

## F1.2 — Leitura de fontes [CONCLUÍDA]

- Módulo load.rs.
- Arquivo examples/core/hello.abs.
- Leitura real de 57 bytes.
- Reconhecimento da extensão .abs.
- Limite de 1 MiB.
- Tratamento de erros de leitura.
- Suporte a caminhos com espaços e acentos.
- Comando temporário source FILE.
- Commit: 736427d.

## F1.3 — Representação interna [CONCLUÍDA]

- Módulo source.rs no Core.
- FileId.
- SourceFile.
- Validação UTF-8 centralizada no Core.
- Constante compartilhada MAX_SOURCE_BYTES.
- Span com intervalos de bytes validados.
- Extração segura de intervalos UTF-8.
- Cálculo de linhas e colunas.
- Suporte a BOM inicial e CRLF.
- Módulo diag.rs.
- Diagnostic, DiagnosticCode e Severity.
- Conversão de SourceError em Diagnostic.
- Apresentação centralizada de erros na CLI.

## F1.4 — Testes de integração [CONCLUÍDA]

- Testes automatizados do executável.
- Verificação de stdout, stderr e códigos de saída.
- Validação dos comandos de ajuda e versão.
- Leitura de fontes reais.
- Testes de argumentos inválidos.
- Testes de caminhos Unicode.
- Testes de arquivos inexistentes.
- Testes de UTF-8 inválido.
- Testes de limites de tamanho.
- Diretórios temporários isolados para testes.

## F2.1 — Lexer S1 [CONCLUÍDA]

- TokenKind e Token.
- Reconhecimento de identificadores e inteiros.
- Reconhecimento de textos e escapes.
- Reconhecimento de booleanos.
- Operadores aritméticos e de comparação.
- Comentários e terminadores.
- Spans associados aos tokens.
- Limite de 200.000 tokens.
- Diagnósticos léxicos.
- Comando temporário tokens FILE.
- Diagnósticos com linha e coluna.

Total: 43 testes aprovados.
Clippy aprovado sem avisos.

Próxima tarefa: F2.2 — AST e Parser.

## Testes e qualidade

Total: 29 testes aprovados.

- CLI unitários: 5.
- Core unitários: 15.
- CLI integração: 9.
- Falhas: 0.

Verificações executadas:

- cargo fmt --all -- --check: aprovado.
- cargo check --workspace --locked: aprovado.
- cargo test --workspace --locked: aprovado.
- cargo clippy --workspace --all-targets
  --locked -- -D warnings: aprovado.

Ambiente verificado: Windows x86_64 MSVC.

## Decisões do projeto

- Dedicação variável, sem carga horária obrigatória.
- Progresso acompanhado por checkpoints.
- Primeiro caso de automação: CSV com dados fictícios.
- Arquitetura mestre 4.0 preservada.
- Repositório exclusivamente local.

## Decisões de arquitetura — E01

- Delimitação de blocos por indentação aprovada pelo autor.
- Utilização de dois-pontos para iniciar blocos.
- Chaves não serão utilizadas para delimitar blocos.
- Lexer deverá reconhecer INDENT e DEDENT quando
  o suporte a estruturas de controle for implementado.
- Inferência de tipos em funções permanece em avaliação.

## Limitações atuais

- A Absoluta lê e valida arquivos .abs.
- Ainda não analisa a sintaxe nem executa programas.
- Diagnósticos com trechos de código ainda não foram
  implementados.
- O cálculo de posições utiliza percurso linear do texto.
- Validação em Linux e CI multiplataforma pendentes.

## Próxima tarefa

E01 — Validar a superfície sintática proposta.

Após sua aprovação, iniciar F2:

- Criação dos tipos de tokens.
- Implementação do Lexer.
- Testes de análise léxica.

## Próximas etapas dependentes

- Parser e AST.
- Lowering.
- Resolução de nomes e verificação de tipos.
- Primeira execução completa de um arquivo .abs.

## Autoria

Gabriel José de Almeida, com assistência de IA.