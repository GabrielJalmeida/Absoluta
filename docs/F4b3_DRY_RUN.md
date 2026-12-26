# F4b.3 — Dry-run estrito

Data: 26/12/2026. Base confirmada: 6cdf580 (main/origin/main), F4b.2
523/523 testes release offline, 416/416 Core debug no trecho recebido,
Clippy, fmt/check finais, build release offline e diff aprovados.
F4b.3 verificada: 549/549 testes debug (428 Core + 121 CLI), fmt/check/Clippy aprovados; release cumulativo com F4b.4a aprovado no Windows; commit pendente.

## Interface de uso original (histórico)

    absoluta programa.abs --dry-run
    absoluta run programa.abs --dry-run --format json
    absoluta programa.abs --dry-run -p politica.toml

A forma direta e run aceitam a flag uma única vez. Check já tem análise
estática, portanto não aceita --dry-run. Flags de filesystem seguem
rejeitadas. O caminho da fonte e a política são lidos pela CLI conforme
o contrato anterior. A CLI não lê outras fontes de dados, stdin nem
fixtures durante o dry-run; o relatório em stdout/stderr é I/O da CLI,
não efeito do programa simulado.

Sem política selecionada, os grants de console de compatibilidade
continuam como teto da sessão simulada. Com política, a mesma
interseção usada por run é aplicada. Preflight conservador pode negar
uma capacidade em ramo não executado; simulação não amplia autoridade.

## Modelo Core

A função dry_run_program recebe CheckedProgram, slice de Vec<u8>
com respostas fictícias, RuntimeLimits e CapabilitySet. O host é
privado e concreto; não recebe adapter real nem possui fallback para
stdin, stdout, arquivos, rede ou serviço. Fixtures são respostas por
ordem de leitura, sem LF/CRLF; o evaluator ainda valida tipo, UTF-8,
controles e limites. Resposta vazia explícita é valor concreto;
fixture ausente é desconhecida, não EOF. Uma fixture maior que
o limite é rejeitada antes de copiar; fixtures não utilizadas não
são lidas. Nesta versão não há flag para carregar arquivos de fixtures
nem valores explícitos na CLI. Fixtures existem só na API Core.

O evaluator existente é reutilizado para evitar semântica paralela.
As capacidades são rechecadas pelo gateway de host e todos os limites
existentes são aplicados. No dry-run, max_steps e max_output_bytes
também têm teto no default mesmo se o chamador Rust solicitar mais
(500.000 passos e 1 MiB de transcript). O resultado contabiliza
escritas simuladas, incluindo prompts, e respostas fictícias fornecidas
ao evaluator, mesmo se uma resposta vier a falhar na validação.

- Complete: caminho simulado chegou ao fim sem falhas. Exit 0.
- Incomplete: leitura alcançada sem fixture; parar imediatamente,
  manter prefixo simulado e posição da leitura, sem inventar ramo ou
  valor. ABS-DRY-001, exit 6.
- Failed: erros lexicais/sintáticos/semânticos, de autorização, entrada
  inválida ou limite/runtime/interno. Preserva exit codes 1–5.

Requisitos estáticos conservadores não são um trace. Um ramo com
ask não executado pode deixar dry-run completo mesmo sem fixture
desde que a capacidade potencial seja autorizada. Falta de capacidade
é erro de preflight, não incomplete por falta de fixture. A execução
real reanalisa fonte e política e não reutiliza decisão de dry-run.

## Relatório

Human: cabeçalho Dry-run: complete|incomplete|failed, informação de
ausência de efeitos reais do script, requisitos potenciais, contagens
e transcript escapado (controles/bidi). Diagnósticos em stderr, como
nos demais comandos humanos. JSON: um objeto em stdout, inclusive
falhas de política/fonte/análise/runtime; stderr vazio para erros
cobertos pelo contrato. Erros de uso permanecem humanos.

Campos do JSON v1: schema_version, mode="dry-run", file, ok, status,
real_script_effects=false, requirements_complete, requirements
(formato de check), simulated_output, simulated_writes,
fixture_responses, missing_input, diagnostics e truncated.
requirements_complete=false em falhas antes de análise completa;
true nos erros/incomplete posteriores à análise de requisitos.
simulated_output é prefixo concatenado das escritas simuladas
e pode conter dados do programa ou da fixture; não é stdout real
de show nem log seguro para publicar. O usuário decide se pode
compartilhar o relatório. Não há arquivo de log automático.

## Gate e limites

12 testes novos Core e 14 CLI: execução pura, transcript rotulado,
fixtures ordenadas, fixture ausente e entrada real disponível ignorada,
ramos, preflight, limites, diagnóstico e regressões. Os testes antigos
com spy no gateway permanecem; UnknownFixture é mais um outcome
Unknown, não sucesso. Testes debug e compilação confirmados no ambiente local do autor em
26/12/2026; first_program deu complete e 5 escritas simuladas; ask deu
incomplete, somente prompt simulado, ABS-DRY-001 em 1:5. Release cumulativo com F4b.4a aprovado (560 ativos),
commit/push ainda não comprovados.

A simulação abrange a linguagem implementada atualmente (pura e console)
e não constitui sandbox geral, plano exaustivo de efeitos, confirmação
de execução futura ou autorização de filesystem. F4b.4a começa com um POC isolado de leitura por handles, sem acesso
de script. A integração futura deve manter a simulação sem fallback
real; escrita segura e proteção de dados pertencem aos gates posteriores.

A interface principal aprovada posteriormente é simulate FILE e simulate FILE --with FILE.toml (F4b.6e candidata). Ver [F4b6e_SIMULATE.md](F4b6e_SIMULATE.md). O alias --dry-run e o contrato JSON v1 são preservados.
