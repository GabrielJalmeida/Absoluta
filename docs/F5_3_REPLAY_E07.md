# F5.3 — Replay explícito de IA e corpus E07

Data: 28/12/2026. Estado: implementação candidata, sem validação Rust executada neste ambiente. F5.2 aprovada nos testes direcionados do autor no Windows. Não promove IA real nem filesystem experimental.

## Objetivo

Executar o caminho inteiro de um script com classificação nativa em um host integralmente simulado: ler fixture, classificar, filtrar, mostrar e salvar uma tabela virtual. A linguagem não exige JSON para usar IA; a tabela resultante continua com as colunas de categoria, status e razão definidas na F5.1. A porta offline da F5.2 valida as respostas e cobra os orçamentos.

Exemplo: [script](../examples/data/ai_classify_simulation.abs) e [fixture](../examples/simulations/chamados-ai.toml).

```powershell
cargo run --quiet -p absoluta-cli --locked --offline -- simulate examples/data/ai_classify_simulation.abs --with examples/simulations/chamados-ai.toml
```

A fixture contém quatro chamados sintéticos, três requisições não vazias e uma abstenção explícita. O vazio usa o fallback sem invocar a porta. Espera-se uma linha financeira, quatro linhas classificadas e duas operações virtuais de arquivo. Nenhum modelo real, credencial, rede ou arquivo de saída do projeto é usado.

## Protocolo de fixture

Mantém simulation_version 1; acrescenta seções opcionais:

```toml
[grants]
read = ["entrada"]
write = ["saida"]
ai = ["classify@1"]

[ai]
replay_version = 1
intent = "classify@1"

[[ai.steps]]
text = "Preciso da segunda via do boleto"
categories = ["Financeiro", "Suporte", "Outros"]
category = "Financeiro"
```

Cada passo declara exatamente um resultado: category (texto), abstain = true, response (texto JSON bruto para casos negativos), ou failure (timeout, unavailable, cancelled, denied). A fixture não configura endpoints, credenciais, executáveis, modelo ou retry. As categorias de um passo são uma lista ordenada e validada, não uma fonte de tipos do script. Casos inválidos declarados como respostas brutas ainda passam pelo decoder do engine. O replay aceita uma sequência vazia para um ramo que não executa.

A identidade da requisição é a tupla versionada de intent, texto exato e categorias ordenadas. Em vez de depender de hash ou posição, compara todos esses valores e só consome o passo se forem iguais. Sem ressincronização, busca aproximada ou chamada alternativa. Esgotamento e divergência param a simulação como incompleta (ABS-DRY-001); passos não utilizados também impedem status completo, embora efeitos anteriores possam constar no relatório virtual. Respostas semanticamente inválidas usam o contrato de fallback da F5.2; falha técnica e falta de replay nunca são disfarçadas como fallback semântico.

Limites opcionais em [ai.limits] apenas restringem: calls, input_bytes, response_bytes, max_text_bytes, max_response_bytes, materialized_bytes. O teto é o da F5.2 (128 chamadas; 512 KiB cumulativos de requisição lógica; 128 KiB cumulativos de resposta; texto individual 8192 bytes; resposta individual 1024 bytes; materialização lógica 8 MiB). Fixture possui também os limites de armazenamento de replay e do TOML. Métricas são orçamentos lógicos, não tokens, memória física, duração ou custo. Nenhuma resposta parcialmente classificada é publicada como tabela completa.

## Autoridade, análise e relatórios

- Efeito potencial ai.invoke -> classify@1, inclusive em ramos não escolhidos. A análise não escolhe modelo.
- A execução ordinária e os ports reais continuam proibindo qualquer script com IA. Somente o checker específico e o host de replay de simulate permitem esta execução.
- Grant explícito de IA separado de console e arquivos; falta de autoridade nega antes de efeitos simulados. O formato de policy existente não concede IA, portanto a presença de policy permanece restritiva neste corte. A autorização de IA real terá seu próprio gate.
- Os arquivos continuam sendo fixtures em memória, com os grants e os limites existentes. Não há gravação automática de dados para gerar replay. Use somente fixtures fictícias.
- O relatório inclui os contadores de passos consumidos/restantes, missing/mismatched e uso lógico da sessão. Não anexa prompts, respostas brutas ou credenciais. A saída solicitada por show permanece parte do transcript simulado, com as regras existentes.
- Não há dependência Rust nova nesta entrega.

## E07 — corpus e avaliação

Corpus [v1](../tooling/ai-eval/corpus_v1.json), sintético em português brasileiro, 144 textos únicos. Cada uma das classes Financeiro, Suporte, Outros e ABSTAIN tem 6 exemplos dev e 30 test (24/120). ABSTAIN significa que não há evidência suficiente para classificação; inclui pedidos ambíguos e conteúdo adversarial. Os rótulos são decisões de projeto, não ground truth validado por especialistas. Não ajustar prompts ou seleção de modelo com base no split test.

SHA-256 de bytes UTF-8 com CRLF normalizado para LF: 274b3e8f18c19a5af3aee207c4c1f8e8fd2307a46d884534502c505bb5919829.

```powershell
python -B tooling/ai-eval/evaluate.py --verify-corpus
python -B -m unittest discover -s tooling/ai-eval -p test_evaluate.py -v
```

A F5.4 produzirá JSONL de respostas brutas por ID, sem segredos, no corpus sintético. O avaliador é local, não invoca modelo, e rejeita IDs desconhecidos, duplicados ou ausentes. Formato: {"id":"fin-07","response":"{\"category\":\"Financeiro\"}","latency_ms":42}; alternativa failure. O relatório separa validade estrutural, acurácia após decisão do modelo, macro-F1 das três classes, abstention recall, cobertura, falhas técnicas e P50/P95. Uma abstenção ou erro em exemplo determinável é miss; uma classe prevista em exemplo ambíguo é falso positivo. Fallback da linguagem nunca é tratado como acerto do modelo. O self-check com respostas oraculares não mede qualidade de IA. Metas provisórias seguem F5.0: ≥90% contrato válido e macro-F1 ≥0,75, sem enfraquecer autoridade ou segurança.

## Validação e gate

Neste ambiente: 5/5 testes Python aprovados e corpus conferido; não há toolchain Rust disponível. No Windows: rodar fmt, check, ai_replay_simulation (padrão e experimental), ai_replay_cli, regressão depth_cli, ambos Clippy e exemplo. Depois, matriz cumulativa debug/release e padrão/experimental, seguida por CI Windows/Linux no checkpoint. A F5.4 será PoC real separada; nenhuma instalação, download de modelo ou chamada paga nesta entrega.


## Evidência Windows — aceite funcional 28/12/2026

Após corrigir um teste interno de effects.rs que inicializava quatro posições em vez de cinco, o autor rodou o gate integral. Matriz padrão: 1043 ativos; experimental: 1099 ativos, ambos debug/release, zero falhas e um ignorado. PoC XLSX: 124 ativos, um ignorado nos dois perfis; fmt/check/Clippy/build/smoke e Python exit 0. Testes direcionados: Core 12/12 padrão e 13/13 experimental, CLI 7/7, depth_cli 3/3, avaliador Python 5/5. Exemplo manual: Simulation complete, três passos correspondidos, zero restantes, 3 chamadas, 188 bytes lógicos entrada e 63 resposta. Nenhuma execução real. CI cumulativa após checkpoint ainda pendente. F5.4a [PoC local](F5_4A_POC_LOCAL.md) é a próxima fatia.
