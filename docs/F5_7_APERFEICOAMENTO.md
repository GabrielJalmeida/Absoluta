# F5.7 — Aperfeiçoamento e desempenho antes do backend

Decisão do autor: 28/12/2026. Direção aprovada; parâmetros abaixo são proposta de engenharia, não resultados. Início somente depois de F5.6 / aceite funcional S4. Fim antes de iniciar F6c (servidor HTTP) e F6d (construção de APIs). O roteiro F6c–h e a aplicação ERP não mudam de escopo. Revisa a decisão anterior de deixar otimizações refinadas para depois da meta do produto: agora haverá uma janela de reforço da base antes do backend; aperfeiçoamentos sem evidência podem seguir adiados.

## Prioridades

1. **Baseline reproduzível:** build release fixo, ambiente, CPU/GPU/RAM, versões, commit, corpus, fixtures, amostras, ordem pareada, cold/warm, mediana, P95, variabilidade e pico de memória quando mensurável. Separar tempo do processo, abertura, parser, análise, runtime, port e sincronização.
2. **Frontend e runtime da linguagem:** lexer/parser/lowering, resolução, tipos, efeitos, interpretador, funções, loops, listas, strings, cálculos e tabelas em workloads representativos. Perfil de CPU e alocação, cópias, ownership, profundidade, limites e custo por etapa. Não adotar VM/bytecode nem reescrever por antecipação; avaliar só se o perfil justificar, com PoC isolada.
3. **Documentos e dados:** reexecutar benchmarks CSV/JSON/XLSX/inspect e conversões usando semântica equivalente; incluir maior tamanho permitido e casos hostis/limites. Comparar decoder puro e ponta-a-ponta separadamente, inclusive journal e no-clobber. Retomar XLSX apenas onde o ganho justificar.
4. **IA:** separar custo do interpretador/contrato, transporte local, prompt e geração do modelo, startup, cache e uso de RAM/VRAM. Medir qualidade E07 no protocolo congelado, custo/latência e abstenção. Não otimizar velocidade à custa de qualidade, autoridade ou segurança de dados. Se mudar modelo/prompt, nova validação independente e registrar protocolo, sem ajustar ao split test.
5. **Robustez e prontidão:** limites de memória/CPU/tempo e profundidade, concorrência apenas se necessária, diagnósticos consistentes, comportamento determinístico onde aplicável, dependências/audit e documentação de limites. Revisar a arquitetura do host antes do servidor (sem implementar HTTP nesta etapa).

## Gate proposto

- Matriz integral debug/release e padrão/experimental, testes novos, fmt/check/Clippy sem warnings, audit e smoke. Windows local + CI Windows/Linux. macOS permanece prévia opcional.
- Perfil e benchmark pareado antes/depois com resultado conferido e sem afirmação de liderança universal. Para cada otimização, explicar o gargalo, equivalência, evidência e regressões. Como critério inicial, priorizar ganhos reproduzíveis relevantes (por exemplo, 10% em gargalo significativo) ou redução comprovada de memória; revisar deterioração de P95/tempo/memória que exceda a variabilidade (por exemplo, 5% persistente), em vez de escolher números à força. Os limiares serão acordados ao iniciar a fase.
- Não reduzir validações XML/JSON/CSV, capacidades, sincronização contratual, journal, limites, semântica de tipos ou transparência da IA para bater concorrentes. Não comparar workloads diferentes como se fossem iguais.
- Fechar a revisão quando as oportunidades prioritárias tiverem decisão baseada em perfil e os ganhos marginais deixarem de justificar complexidade; registrar backlog e perdas conhecidas, aceitar planejamento do próximo marco com o autor. A meta de excelência permanece contínua em F6g/F7, sem bloquear indefinidamente a construção do ERP.
