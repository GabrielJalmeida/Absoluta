# F6c.3m / E4.4d — Admissão por cliente (experimental)

30/12/2026. Base aceita: PR #38, main `09b562228bbf65b2073c07c3bea7c72289e1842f`.
[Evidência anterior conferida](evidence/E4_4BC_RESULTS.json).
A fatia foi preparada em branch separada e segue para CI completo;
não homologar G3a ou escolher executor antes da revisão.

## Contrato de ensaio

- Usar apenas três identidades fictícias fixas do operador (a/b/c).
  Identidade não vem do body, não há cadastro dinâmico ou autenticação
  real. Identidade desconhecida é recusada antes de criar processo,
  ticket ou contador.
- Preservar regra global 2 reservas ativas, 2 pendentes, 128 KiB
  retidos (request até 64 KiB). Por cliente 1 ativo, 1 pendente e
  64 KiB retidos. Limites cumulativos e contabilidade atômica; não
  aumentar os tetos do SO ou renovar o deadline.
- FIFO entre tickets atualmente elegíveis. Se A já ocupa a sua
  reserva ativa, seu ticket mais antigo não impede que B ou C
  utilizem capacidade global livre. Dentro de cada cliente manter
  ordem dos tickets. Não prometer fairness absoluta sob saturação
  global, escalonamento do SO ou múltiplas réplicas.
- Rejeição explícita sem spawn/retry se tenant excede seus limites.
  Cancelamento/deadline em fila libera apenas a reserva daquele
  cliente. Limpeza incerta mantém reserva e bloqueia o pool.
  Quotas de E4.4b-v2 e supervisor E4.4c continuam obrigatórios,
  sem autoridade nova.

## Gate pré-registrado

Seis novos testes locais/CI verificam saturação e bypass somente
de ticket inelegível, bytes, cliente desconhecido, expiração
individual, falha de limpeza e validação de política fixa. Manter
os testes anteriores do pool sem policy (FIFO original).
CI deve repetir o fixture Rust real no Windows e Linux: A e B
hold gateados, A pendente; recusar terceiro pedido de A, excesso
de bytes de A e identidade desconhecida sem spawn; C pendente
progride após limpeza de B enquanto A ainda ocupa sua reserva.
Em seguida A é encerrado, seu pedido pendente conclui e B
recupera. Verificar 8 cenários / 5 filhos diretos recolhidos por
SO, 3 recusas sem spawn, 2 slots ativos e 2 pendentes de pico,
nenhum tenant com >1 slot ativo ou pendente; 16 bytes de pico
no fixture, contadores finais zero, quotas nativas/monitoradas
conferidas, JSON com SHA/hash e ZIPs revisados. Resultados da
invocação 42, 16 e 15 verificados dentro do fixture; não guardar
payloads. Nenhum dado real.

## Situação

42 testes Python locais (36 cumulativos e 6 novos) passaram no
Linux; simulação de processos sintéticos substitutos passou
8/8 cenários. **Não é execução Rust nem validação Windows**;
CI desta fatia pendente. Nenhuma alteração de sintaxe,
core, dependência, HTTP, DB, grants ou release. Não constitui
autenticação, isolamento de dados/árvore, contenção física
global, garantia de latência ou sandbox. Capacidade por
cliente baseada em contadores lógicos, não CPU/RSS reais.
Após evidências, revisar G3a estritamente no perfil A simulado.

## Aceite (30/12/2026)

PR #39 integrado em `d41c73c76031be8bea1ebc1f7b46f0d18c59d67d` após
CI 52749477781 e distribuição 52749477861 verdes. [Evidência revisada](evidence/E4_4D_RESULTS.json):
16/16 cenários, 10 filhos recolhidos, seis recusas sem spawn; picos 2/2/16 bytes,
contadores finais zero, seis ZIPs/hashes e quotas conferidos. G3a aceito no
[recorte estrito de simulação E3](F6C_3_GATE_REVIEW.md); sem auth/sandbox
ou limite físico global. O status anterior registra a preparação histórica.
