# F5.4 — Parecer de validação de IA real e decisão do autor

Data: 28/12/2026. Evidência: saídas e relatórios JSON fornecidos pelo autor, sem acesso direto ao Windows e sem reexecutar modelos. F5.4a local aceita no E07; F5.4b remota aceita apenas como PoC de conectividade e contrato no smoke. Não é homologação de execução por programas .abs.

## Modelo local

Qwen3 4B Instruct, Q4_K_M, Ollama 0.40.26, digest completo 0edcdef34593eac1aa2be9c7d06c432dcf81945adca5eca2f27662c18f168ba0. Modelo de 2.497.293.803 bytes. Servidor reportou 2.874.062.929 bytes residentes, todos como VRAM (não medição independente). Corpus E07 congelado: 24 casos DEV, 120 TEST. Parâmetros: num_ctx 2048, num_predict 64, seed 42, temperatura 0; keep_alive 5m.

| Métrica | DEV (segunda rodada) | TEST |
|---|---:|---:|
| Observados | 24/24 | 120/120 |
| Contrato válido | 100% | 100% |
| Acurácia nos casos determinados | 100% | 97,78% |
| Macro-F1 das três categorias | 1,000 | 0,95692 |
| Recall de abstenção | 100% | 80% |
| Acerto global incluindo abstenção | 24/24 | 112/120 |
| Falhas técnicas | 0 | 0 |
| Mediana HTTP | 178,960 ms | 186,025 ms |
| P95 HTTP | 189,611 ms | 225,903 ms |
| Mediana cliente Python | 892,328 ms | 911,392 ms |
| Aquecimento HTTP (fora da medição) | 180,006 ms | 14.046,801 ms |

Em TEST: 30/30 Financeiro, 30/30 Suporte, 28/30 Outros; 24/30 abstenções esperadas corretas. Oito erros semânticos: duas abstenções excessivas e seis classificações de entradas que deveriam resultar em abstenção (quatro Financeiro, duas Suporte). Não confundir contrato válido com resultado correto. Não usar este conjunto para calibrar prompts/modelos em F5.7; preparar conjunto novo independente. O Ollama reportou cache de prompts; o resultado não é benchmark de texto longo nem tempo integral da futura CLI Rust.

Aprovação: critérios E07 >=90% contrato válido, macro-F1 >=0,75 e zero falhas técnicas satisfeitos. Não permite concluir qualidade universal, ausência de egress externo ou segurança para ações irreversíveis. Endpoint observado local; afirmação de modo offline autorizada pelo autor; verificação independente permanece no gate E10.

## Gemini remoto

Modelo gemini-3.1-flash-lite, versão observada homônima. Primeira rodada dev-smoke: 4/4 observados, 100% contrato válido e acerto dos quatro casos, 833 tokens observados (806 prompt, 27 output), mediana HTTP 1.925,697 ms, P95 5.898,472 ms, sem falhas. Campo gate_passed false é intencional: smoke não homologa qualidade. Segunda rodada: 2 tentativas, 1 resposta observada, transport_timeout; rodada incompleta, sem retry e sem inferência de qualidade. Não há evidência de causa do timeout (rede/serviço/cliente); não atribuir à qualidade do modelo ou alegar custo zero.

A prova demonstra comunicação e tratamento de falha com credencial fornecida pelo operador. O conjunto DEV remoto de 24 e eventual TEST remoto continuam opcionais, mediante autorização consciente de cotas e custos; não comparar diretamente quatro observações Gemini com 120 observações Qwen, nem declarar vencedor geral. Testes Python cumulativos: 29/29 Windows após correção de dois erros SSL provocados por clear=True no mock de ambiente; preservar as outras variáveis. A correção consolidada acompanha este pacote.

## Decisão multiprovedor

O autor solicitou explicitamente liberdade para escolher modelos locais ou remotos de acordo com hardware, orçamento e acesso. A qualidade do modelo é propriedade avaliada separadamente do contrato da linguagem. A operação ai.classify continuará a mesma. A conectividade não depende de aprovação de um fornecedor/modelo específico. A infraestrutura não exige serviço pago para desenvolvimento ou CI.

Próximo F5.5: implementação e validação de [arquitetura multiprovedor](F5_5_MULTIPROVEDOR.md) com base Rust completa. F5.6: homologação; F5.7: aperfeiçoamento obrigatório antes de backend/APIs. Não reduzir os critérios de autorização, isolamento, simulação ou validação semântica.
