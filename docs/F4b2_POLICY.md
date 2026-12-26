# F4b.2a — Políticas explícitas e limites de console

Checkpoint base confirmado: a801ef0 (main/origin/main), F4b.1 concluída.
485 testes release offline, 400 Core debug no trecho final, fmt/check,
Clippy e build release offline aprovados. F4b.2a: 508/508 testes debug
(401 Core + 107 CLI), fmt/check e Clippy aprovados. Cargo.lock atualizado
pelo Cargo; revisão cumulativa F4b.2b aprovada em release offline (523/523). F4b.2 commit/push confirmado em 6cdf580.

## Decisão de ergonomia (26/12/2026)

Autor aprovou manter o modo simples e abreviar a CLI avançada:

| Finalidade | Forma principal | Abreviação | Estado |
|---|---|---|---|
| Política externa | --policy FILE.toml | -p FILE.toml | Verificada em debug |
| Conceder leitura de arquivos | --read DIR | -r DIR | Reservada, negada até o adapter seguro |
| Conceder criação de arquivos | --write DIR | -w DIR | Reservada, negada até o adapter seguro |

As formas --allow-read e --allow-write da baseline eram propostas e não
foram lançadas. As novas formas são CLI, não sintaxe .abs. Não existe
grant genérico: leitura e escrita nova são distintas, sem overwrite,
delete ou acesso a outros diretórios. O arquivo de política não concede
acesso a arquivos. Sem flag, sem grant externo. Não aceitar flags
filesystem como no-op: o comando falha com ABS-CLI-001 até existir adapter.

## Modelo de autoridade v1

Sem seleção explícita de política, a CLI continua permitindo console
(read/write) dentro dos limites padrão. Nenhuma política é carregada
automaticamente do diretório de trabalho ou do programa, nem do ambiente.
Com política, cada permissão omitida é negada, inclusive se faltar a
seção console. O valor true permite apenas uma operação já concedida
pelo chamador confiável. O valor false ou omitido nega. A interseção é
feita também se a autoridade base for mais restrita que a política.

    policy_version = 1

    [console]
    read = false
    write = true

    [limits]
    max_steps = 100000

Apenas as chaves acima e os nove limites de RuntimeLimits são reconhecidos:
max_steps, max_text_bytes, max_total_text_bytes, max_output_bytes,
max_input_bytes, max_total_input_bytes, max_list_items,
max_total_list_items e max_call_depth.

Valores de limites são inteiros de zero até o teto padrão do runtime;
valor acima do teto é erro (não se concede limite extra). Ausência
mantém o teto padrão, e a política sempre é intersectada com limites
da autoridade base (mínimo de cada valor). Não altera os limites de
lexer/parser/recursos nativos. Uma política não é uma garantia de que
o programa terminará dentro de determinado tempo.

Somente TOML v1, arquivo regular selecionado explicitamente por caminho
do SO relativo ao cwd da invocação ou absoluto, extensão .toml e até
16 KiB em UTF-8 (BOM inicial aceito). A leitura usa limite mesmo se o
arquivo crescer; metadados são checados antes/depois da abertura.
Não é o adapter de filesystem do script; não garante isolamento de
caminho, resistência a substituição de arquivos ou ausência de bloqueio
em SO hostil. A política deve ser escolhida de um local confiável.

Chaves não conhecidas, tipos inesperados, versões não suportadas,
duplicatas TOML, arquivo ausente ou erro de leitura abortam antes de
executar. Nunca imprimir conteúdo da política em diagnósticos. Somente
uma política por execução; sem merge automático. A dependência toml
(1.2.3) já aparece no Cargo.lock pelo winresource; passa a ser dependência
direta da CLI. O lockfile foi atualizado pelo Cargo e passou em check/test --locked;
não foi editado manualmente. Core continua sem dependências externas.

## CLI e resultados

    absoluta examples/core/first_program.abs -p examples/policies/console-output.toml
    absoluta check examples/core/ask.abs --policy examples/policies/console-output.toml --format json

O primeiro comando deve executar normalmente. O segundo deve reportar
ABS-CAP-001 (exit 4) sem prompts nem entrada interativa. Check sem política
mantém a análise host-free e o contrato anterior. Check com política
valida os requisitos potenciais antes de qualquer execução; não avalia
os budgets de execução. O relatório JSON de uma análise completa com
grant ausente conserva requirements e ok=false. Erros de política,
lex/parser/semântica ou análise incompleta não produzem lista de
requisitos supostamente completa. Run repete a análise e a autorização
concreta do Core, utilizando a política lida naquela invocação; não
reutiliza grants de check, outra invocação ou arquivo alterado depois.

ABS-CAP-001: grant ausente. ABS-CAP-004: política inválida ou indisponível.
Ambos exit 4; ABS-CLI-001/exit 1 permanece para argumentos inválidos, e
ABS-RUN-003/exit 3 para orçamento de runtime excedido. Erro antes da
execução não produz stdout do script; relatórios check e stderr de run
seguem o formato selecionado. Erros de uso da CLI continuam humanos.

## Gates

1. Regenerar Cargo.lock com cargo check --workspace --offline uma vez;
   conferir alteração, sem editar checksums. Se o cache faltar, permitir
   atualização normal de dependências uma vez, depois retomar --locked.
2. fmt, check, test debug, Clippy, test/build release offline.
3. Testar CLI manualmente com as duas políticas de exemplo.

Os gates de debug e a execução manual de console-output.toml (show
permitido, ask negado) foram confirmados. F4b.2b verificada modela os
escopos lexicais; ver F4b2_ESCOPO_ARQUIVOS.md. Dry-run estrito em candidata F4b.3 (ver F4b3_DRY_RUN.md); adaptadores
reais continuam pendentes.
A aprovação de F4b.2a não é aprovação de filesystem, rede ou sandbox.
