# F6g.3 — Comparação experimental A/B/C com catálogo checked

02/01/2027. Homologada no #105 (ver aceite ao final), base aceita #104, main `de2f6eefc767ca35f86d056fd3d74bac04b67c51`, árvore `588f3bc058e49c3df7a08d14a6f4f87530f9e79c`. [F6g.2b](F6G_2B_POSTGRES_PROFILE.md) confirma 45 amostras PG Linux e invariantes após perda de resposta de commit. Esta mudança **não** integra B/C no servidor ou transforma a simulação em banco, HTTP ou I/O real.

## Ponto de partida

[E3 anterior](F6C_4_E3_RESULTS.md): três modelos válidos em workload de inteiros. A baseline provisória, C ganho misto médio +3,86% Linux/+5,39% Windows, inferior ao limiar 25% aprovado; B sem ganho. Reutilizar o coordenador, sem duplicar schedulers. A retém worker durante fake I/O; B retém worker enquanto bridge fake responde; C libera compute enquanto mantém a reserva e entrega a continuação possuída. Sem suspender evaluator dentro de uma função .abs.

## Novo workload de domínio (test-only)

- Começar com 32 produtos fictícios por requisição, snapshot sintetizado pelo teste (não origem do cliente). Mudar quantidade e nome de um produto via raiz pública existente `atualizar` do fixture `domain_http.abs`. Exigir resultado nominal `ok` e catálogo inteiro igual à referência independente.
- Codificar e possuir a lista real retornada, em JSON posicional bounded; sem borrow do evaluator, sem estado global, sem persistência. Depois da espera fake (ou diretamente no puro), decodificar e executar a raiz `listar`; validar lista inteira e quantidade atualizada. Publicação do resultado lógico ocorre só após checkpoint final; não publicar a lista a um catálogo compartilhado. Falha de controle limpa continuação.
- Mesma autoridade e contrato checked de módulo para todos os modelos, original deadline de 2 s e token, 4 principais, 4 ativos + 4 pendentes, 2 slots compute, 2 slots fake I/O. Reserva **lógica** conservadora de 64 KiB por job de domínio (8 × 64 KiB = 512 KiB); JSON da etapa e continuação limitados a 16 KiB. Não é quota de heap/RSS, nem inclui memória temporária da decodificação/execução.
- Orçamento lógico cumulativo de evaluator por requisição: 100.000 passos, 128 KiB texto total, 16.384 itens de lista; limites por valor 4 KiB texto/64 itens e profundidade 16; console input/output 0. Debitar uso real da primeira e segunda invocação, inclusive no erro observado. Codec valida limites independentes em cada fronteira e não é medido pela ledger do evaluator. Não alterar limites reais do servidor.
- Gate funcional: resultados/conteúdo/receipts e uso cumulativo idênticos nos três modelos para lotes puro/misto (96 respostas); cancelamento observado depois de prepare em cada modelo sem segundo dispatch, com receipt Unknown, recuperação em novo ticket; cancelamento após compute impede publicação. Testes escalares e controle anteriores intactos.

## Protocolo da comparação

Preservar calibração aprovada E3 (ver [protocolo](F6C_4C_EXECUTOR_COMPARISON.md)): 5 trincas por workload/host, ordens ABC/BCA/CAB/CBA/ACB; workloads puro e misto (50% puro, 25% fake 5 ms, 25% fake 50 ms); 24 aquecimentos e 200 sucessos por processo, nenhuma repetição automática de ticket, quatro cancelamentos gateados extra. 30 processos × 200 = 6.000 sucessos/host, 12.000 nos dois hosts **para o domínio**, além dos ensaios escalares anteriores. Closed-loop depth 2 por principal, não carga aberta ou ERP real. Medir throughput útil, p50/p95/p99, occupancy, RSS/HWM amostrado, cancel p95 descritivo; mesma fórmula e bootstrap seed 601. Verificar contabilidade de passos, texto e itens por ticket igual entre todos os processos de domínio no host. Screen pré-aprovado ≥25% ganho misto médio, IC inferior >0, regressão p95 puro ≤10%, sem promover automaticamente. 5 pares limitada capacidade inferencial.

```text
python scripts/ci/backend_e3_comparison.py --fixture domain --output e3-domain-results
```
CI E3 executa os ensaios escalar e domínio distintos em Linux/Windows, preserva JSON bruto/logs no mesmo artefato com subdiretório domain e publica `E3_DOMAIN_SUMMARY` e `E3_DOMAIN_EVIDENCE`. Exigir 21/21 obrigatórios (inclui PG; expandir trigger PG a mudanças de core do qual depende), 2/2 E3 e registrar preview separado. Gatilho E3 também observa mudanças no fixture de domínio. Validar SHA exato, 30 processos por host, amostras, checksums, uso lógico e screens; antes/depois de merge conferir árvore. Parser Python validado localmente com traço escalar/domínio e rejeição de accounting ausente; Rust exige CI.

## Interpretação

Não inferir produção, desempenho de I/O real, segurança de tenants, deploy, ou superioridade de linguagem. Não escolher novo scheduler sem evidência e consentimento para decisão de arquitetura. Manter A provisório; F6g.4 operação e pacote local após aceitação/revisão. Sem nova dependência, sintaxe, API pública ou código de produção.

## Aceite (#105, 02/01/2027)

Merge `e8719e06dcd48716f41fcacd8c4e0152dd8896b0`, árvore `775d94f8e8ac29cea9de6e5a8ffaef6a983bee65`; head `7c18f1184ba3d6a59ea3a1ad25c3be9bab986fe6`, checkout CI `02fe5f96f6948da163ede872da37a359c84d0e80` (pais e árvore verificados). 21/21 obrigatórios, E3 2/2 e preview 4/4, macOS opcional skipped. [Run E3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53247908636): artefatos Linux 18445597307 e Windows 18444409083, SHA256 e CRC verificados. 120 logs brutos, 24.000 sucessos (12.000 domínio + 12.000 escalar) e 480 cancelamentos; conferidos hashes por log, contabilidade por ticket, RSS válido por processo, source hashes LF/CRLF, ordem e recálculo de métricas/screens. Trace domínio idêntico nos dois SO: `d256e2b83896728d384d9f1d41ed7eb01dd1df0d70b70f268a10e9b973429a6a`.

| Domínio | B ganho misto pareado | C ganho misto pareado | C IC bootstrap 95% | C p95 puro variação |
|---|---:|---:|---:|---:|
| Linux | +0,056% | +5,606% | [5,404%; 5,824%] | +0,064% |
| Windows | -0,132% | +7,432% | [7,077%; 7,732%] | +0,210% |

Escalar C +4,136% Linux/+4,163% Windows, B negativo. A retida provisoriamente: nenhum screen satisfez 25%; C também elevou p95 misto de 103,845 para 117,695 ms Linux e 114,831 para 121,702 ms Windows. RSS transitório ausente somente em alguns processos escalares, todos os processos com amostra válida. Não é ERP real, SLO ou escolha de produção.
