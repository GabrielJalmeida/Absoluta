# F5.0 — Revisão inicial e proposta de arquitetura de IA nativa

28/12/2026 — direção de IA explícita e classificação aprovada pelo autor; implementação e homologação pendentes.
Referências: PROJETO_FINAL_ABSOLUTA.md §§8–9 e 15/F5,
REVISAO_ESTRATEGICA.md, experimentos E07 e E10.
A decisão de avançar após F4d.6i não implica aprovação automática
de fornecedor, modelo, novas dependências ou custos.

## Identidade e primeira entrega

IA nativa é uma operação explícita do programa, implementada no
catálogo semântico, não uma chamada ao modelo no parser ou um modelo
treinado do zero. O primeiro caso é classificar uma coluna Text,
preservando todas as linhas, tipos, ordem e proveniência.

Sintaxe-alvo da baseline, ainda não executável:

    read chamados from: "entrada/chamados.csv" columns:
        text id
        text texto

    classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
    show classificados
    save classificados to: "saida/classificados.csv"

A declaração continua sem chaves. Opções nomeadas como read/save.
Resultado acrescenta categoria, categoria_status e categoria_reason.
O nome de saída deve ser livre junto com os dois sufixos reservados;
o fallback, se presente, deve ser uma das categorias declaradas.
Falhas de infraestrutura, autorização, cota e cancelamento abortam,
não se disfarçam de fallback. Categoria "Outros" válida por decisão
do modelo distingue-se de fallback pela coluna de status.

A análise estática deve reconhecer o alvo a partir da tabela,
não consultar nenhum modelo. No snapshot F4d observado, parser.rs
suporta comando nomeado genérico, mas TokenKind não inclui Dot:
a descrição antiga de que ai.classify já era reconhecido não
correspondia à implementação. F5.1 precisa integrar nome qualificado
de forma limitada, com testes para float, comandos existentes,
pontos malformados e diagnósticos. Não criar acesso arbitrário a
membros, módulos, registry remoto ou provider na gramática.

## Comparação inicial de alternativas

| Caminho | O que aproveitar | Limite / decisão provisória |
|---|---|---|
| Fake/replay interno Rust | Determinismo, testes completos, interfaces e CI offline | Obrigatório antes de I/O; não mede inteligência real |
| Ollama local | API de inferência local e formato de saída por JSON/schema | Candidato para primeiro PoC real, sem impor modelo; verificar aceleração, licença, configuração, rede e memória |
| llama.cpp / llama-server | Controle de inferência, gramáticas e backends CPU/GPU | Alternativa local a medir; maior custo de configuração e compatibilidade a confirmar |
| Provider HTTP remoto com saída estruturada | Modelos hospedados e esquema de resposta documentado | Opcional posterior; custos, latência e dados saem da máquina; exige autorização |
| Orquestração externa/agentes | Composição de etapas em casos complexos | Não necessária ao classify@1; nova dependência e superfície de autoridade sem benefício demonstrado |
| Treinar modelo próprio | Controle potencial de pesos e dados | Não é necessário para IA nativa nem está no caminho crítico de 1.0 |

Fontes técnicas oficiais consultadas:
- Ollama, Structured Outputs: https://docs.ollama.com/capabilities/structured-outputs
- Ollama, GPU: https://docs.ollama.com/gpu
- llama.cpp, documentação de gramáticas, suporte a subconjunto de JSON Schema: https://github.com/ggml-org/llama.cpp/tree/master/grammars
- llama.cpp, projeto e backends: https://github.com/ggml-org/llama.cpp
- OpenAI, exemplo de contrato remoto estruturado e exceções: https://platform.openai.com/docs/guides/structured-outputs

As APIs podem mudar; fixar versões de software/modelo/quantização
e verificar seus contratos no PoC. Não foi feita chamada real a
nenhum desses serviços. Documentação de GPU Ollama menciona Vulkan
em Windows/Linux, mas não identifica explicitamente a RX 6600 no
resultado consultado. Ryzen 5 5500, 16 GB RAM e RX 6600 informados
pelo autor exigem teste local real. Não prometer aceleração ou
quantidade de tokens por segundo. Começar com modelo pequeno
quantizado candidato e comparar qualidade, RAM/VRAM e latência.

## ADR proposta: porta neutra, uma operação de cada vez

Parser/checker/catalog → plano de efeitos → autorização e orçamento
do host → engine classify@1 → AiProvider → bytes brutos → validação
determinística → resultado tipado ou erro. Cabe ao host selecionar
provider/modelo configurado, nunca a uma linha de dados. I/O fica
fora do Core puro. Provider fake/replay não pode encaminhar à rede.

Saída aceita inicialmente: objeto JSON exatamente com category
Text contida no enum de opções, ou abstain igual a true; nenhum
outro campo. A estrutura é validada independentemente do provider,
inclusive UTF-8, limites, duplicatas, JSON trailing e domínio. Não
aceitar código, ferramentas, comandos ou destinos instruídos pelo
modelo. A saída estruturalmente correta não prova a classificação
semanticamente verdadeira.

Cada linha envia somente o texto selecionado e as categorias
necessárias; associa-se localmente por índice. Origem importada
não vira autoridade. Não enviar IDs, outras colunas, segredos,
caminhos ou credenciais. Limitar texto, categorias, bytes de
resposta, chamadas, tempo e tabela de saída. A ausência de grant
deve negar antes de qualquer invocação; local não é exceção.
Validação de proveniência e egress E10 permanece obrigatória.
Sem retry automático de gasto incerto; cancelar cliente não garante
cancelamento no servidor. Sem persistir prompts pessoais, respostas
brutas ou gravação real em replay; logs de metadados minimizados.

## Fatias executáveis previstas

1. [F5.1 validação direcionada Windows aprovada](F5_1_CLASSIFY_TIPOS.md): sintaxe-alvo, catálogo classify@1, tipos, esquema de saída,
   efeito planejado; manter execução indisponível até porta validada.
   Regressão do parser e checker, inclusive profundidade.
2. [F5.2 aprovada nos testes direcionados Windows](F5_2_ENGINE_FAKE.md): porta e engine isolados com provedor fake/spies, limites,
   decoder estrito, falhas/fallback. Execução offline por API de host;
   integração do simulate e grants de script no próximo gate.
3. [F5.3 validada no Windows](F5_3_REPLAY_E07.md): replay versionado, associado exatamente ao texto e às categorias ordenadas da requisição sintética, sem rede nem gravação automática de dados reais; corpus E07 e avaliador offline.
4. [F5.4a candidata](F5_4A_POC_LOCAL.md): PoC local real separada, escolha de modelo/adapter por medição;
   confirmar versão, licença, hardware, endpoint restrito e ausência
   de egress não autorizado. Testes offline Windows 16/16 e E07 local real aceito, conforme [parecer F5.4](F5_4_ACEITE.md).
   [F5.4b candidata — Gemini API](F5_4B_GEMINI_API.md): suporte multiprovedor solicitado pelo autor; opt-in remoto e segredo por configuração de host, não na gramática. Sem integração Rust nesta fatia; smoke Gemini 4/4 completo e repetição interrompida por timeout; sem gate de qualidade remoto. [F5.5](F5_5_MULTIPROVEDOR.md) define escolha de modelos e adapters por protocolo.
5. F5.5: read→classify→save de chamados fictícios, autorização explícita
   e política, saída/falha parcial, segurança e avaliação.
6. F5.6: matriz cumulativa, auditoria de novas deps, CI, aceite S4.

Metas exploratórias existentes E07, a confirmar antes de congelar
o corpus: ≥100 casos balanceados com ambiguidades e negativos;
100% comportamento esperado no contrato, zero bypass de policy,
≥90% respostas estruturalmente válidas e macro-F1 ≥0,75 no
corpus definido. Avaliar coverage, abstain/fallback, P50/P95,
uso de tokens/memória/custo e erros por classe. Nunca somar
fallback correto ao sucesso do modelo sem distingui-lo. Comparar
mesmo corpus e parâmetros registrados, sem ajustar no teste.
As metas são provisórias, não resultado ou garantia universal.

Após S4, [F5.7 aperfeiçoamento e desempenho](F5_7_APERFEICOAMENTO.md) obrigatório por decisão do autor e então trilha principal F6c–h backend/HTTP APIs e ERP; browser
experimental conforme prioridades anteriores. Sem treinamento de
modelo próprio, agentes com ferramentas ou serviços pagos no caminho
crítico. A direção e sintaxe-alvo foram aprovadas pelo autor em 28/12/2026.
As escolhas de provider/modelo continuam provisórias e dependem de
protótipos, avaliação e decisão explícita se houver custo ou egress.
