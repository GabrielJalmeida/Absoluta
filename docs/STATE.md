# ABSOLUTA — Estado de desenvolvimento

Data: 19/12/2026
Baseline: 4.0
Spec: 0.1-draft
Branch: master
Último commit confirmado: 3e1ce66
Fase: F1 — Fundamentação e fonte real
Etapa: F1.2 concluída; F1.3 próxima

## F0 — Fundação [CONCLUÍDA]

- Workspace com dois crates: absoluta-core e absoluta-cli.
- Rust e Cargo 1.100.1.
- Rust Edition 2024.
- Cargo resolver 3.
- Toolchain fixada e validada.
- Git inicializado.
- Documentação mestre incorporada.
- Primeiro commit realizado: be15af1.

## F1.1 — Estrutura da CLI [CONCLUÍDA]

- Leitura de argumentos com args_os().
- Implementação dos comandos --help e --version.
- Identificação das versões da CLI e do Core.
- Tratamento de argumentos inválidos.
- Separação entre stdout e stderr.
- Códigos de saída para sucesso e falha.
- Clippy aprovado sem avisos.
- Commit: 3e1ce66.

## F1.2 — Leitura de código-fonte [CONCLUÍDA]

- Criação do módulo load.rs.
- Criação do primeiro arquivo examples/core/hello.abs.
- Leitura real dos primeiros 57 bytes de código-fonte.
- Reconhecimento da extensão .abs.
- Limite de leitura de 1 MiB.
- Validação de UTF-8.
- Tratamento de arquivos inexistentes.
- Suporte a caminhos com espaços e acentos.
- Comando temporário de desenvolvimento: source FILE.

## Testes automatizados

Total confirmado: 5 testes aprovados.

- reads_hello_source: aprovado.
- rejects_invalid_extension: aprovado.
- accepts_empty_source: aprovado.
- accepts_source_at_size_limit: aprovado.
- rejects_source_above_size_limit: aprovado.

## Testes manuais

- Comando --help: aprovado.
- Comando --version: aprovado.
- Argumentos inválidos e adicionais: aprovado.
- Leitura de hello.abs: aprovado.
- Arquivo inexistente: aprovado.
- Extensão incorreta: aprovado.
- Ausência de caminho: aprovado.
- Caminho com espaços e acentos: aprovado.
- UTF-8 inválido: rejeitado corretamente.
- Códigos de saída verificados.

## Qualidade

- Cargo fmt: aprovado.
- Cargo clippy: aprovado sem avisos.
- Cargo test: 5 aprovados, 0 falhas.
- Ambiente validado: Windows x86_64 MSVC.

## Decisões do projeto

- Desenvolvimento sem carga horária obrigatória.
- Progresso medido por funcionalidades e checkpoints.
- Primeiro caso de automação: leitura e filtragem
  de CSV com dados fictícios.
- Arquitetura mestre 4.0 preservada.
- Repositório permanece local, sem publicação autorizada.

## Limitações atuais

- A Absoluta reconhece e lê arquivos .abs, mas ainda
  não interpreta nem executa seu conteúdo.
- A validação UTF-8 ainda está na CLI.
- O comando source é temporário e exclusivo
  do desenvolvimento.
- Lexer, parser, AST, type checker e interpretador
  ainda não foram implementados.

## Próxima tarefa

F1.3 — Representação interna do código-fonte.

- Criar o módulo source.rs no Core.
- Implementar FileId e SourceFile.
- Transferir a validação UTF-8 para o Core.
- Implementar Span e posições de linha e coluna.
- Adicionar diagnósticos iniciais.
- Implementar testes automatizados dessas estruturas.

## Próximas etapas dependentes

- F1.4 — Testes de integração.
- F2 — Lexer, parser e AST.
- F3 — Primeira execução completa de um arquivo .abs.

## Controle de versões

- be15af1: fundação oficial do projeto.
- 3e1ce66: implementação inicial da CLI.
- F1.2: implementação verificada, aguardando commit.

## Autoria

Gabriel José de Almeida, com assistência de IA.