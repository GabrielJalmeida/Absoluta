# ABSOLUTA — Diretriz permanente de excelência e revisão comparativa

Decisão do autor: Gabriel José de Almeida, 26/12/2026.
Complementa a baseline 4.0 e a diretriz de dados e visualização em
[REVISAO_ESTRATEGICA_DADOS.md](REVISAO_ESTRATEGICA_DADOS.md).
Aprovada a obrigação de investigar e comparar antes das etapas
apropriadas, não a adoção antecipada de bibliotecas ou sintaxes.

## Objetivo

A Absoluta não deve reproduzir convenções apenas porque são populares.
Existe um acervo amplo de linguagens, frameworks, bibliotecas, padrões,
fracassos e soluções comprovadas. Aprender com ambos: o que funciona,
por que funciona, o que falha, por que falha e quais compromissos foram
necessários. Conservar soluções excelentes, corrigir limitações com
evidências, rejeitar escolhas que não se encaixam no projeto e inovar
quando houver vantagem demonstrável.

Objetivo do autor: uma linguagem que seja escolhida quando se quer
construir software realmente bem feito. Isso exige ergonomia, segurança,
confiabilidade, eficiência, manutenção e interoperabilidade, não
apenas menos linhas de código. Superioridade é uma hipótese que deve
ser demonstrada para workloads e requisitos definidos, não uma promessa
de que a linguagem superará tudo em todas as dimensões.

## Método de revisão a cada domínio relevante

1. Definir tarefas reais, critérios de sucesso, restrições, ameaça,
   público, significado semântico e limites de recursos.
2. Investigar linguagens, frameworks, bibliotecas e padrões relevantes:
   documentação oficial e RFCs, implementações, benchmarks reproduzíveis,
   bugs e incidentes documentados, limitações, migrações e práticas de
   manutenção. Registrar fonte, versão, data e contexto.
3. Montar matriz de comparação. Uma falha de uso, uma configuração ruim,
   uma limitação arquitetural e uma vulnerabilidade são diferentes.
   Não declarar uma ferramenta ruim com base em exemplo isolado.
4. Prototipar alternativas (incluindo a opção de não criar recurso).
   Comparar sintaxe simples e avançada mantendo um mesmo contrato
   semântico, tipos previsíveis, erros claros e privilégios mínimos.
5. Medir resultados equivalentes, custos, latência/throughput, pico de
   memória, tempo de desenvolvimento/manutenção, qualidade e segurança.
   Publicar fixtures, método, versões, hardware, limites e falhas.
   Não alterar resultados ou omitir negativos para favorecer Absoluta.
6. Decidir por ADR com o autor: o que preservar/adaptar/evitar, razão,
   alternativas, resultados, impacto em dependências/licenças, riscos
   aceitos, testes e critérios para reabrir a decisão.
7. Incluir casos de regressão, documentação e verificação no gate
   correspondente. Revisar decisão quando evidência nova justificar.

Este método não autoriza alteração dos gates de segurança ou do roadmap.
Não impor dependências pagas, serviços externos, IA obrigatória, VM,
microserviços, servidor ou framework por antecipação. Usar soluções
maduras quando preservarem os contratos e a identidade da Absoluta;
reimplementar somente se houver uma razão técnica mensurável.

## Domínios e pontos de revisão

### Dados e visualização

Antes de F4c, comparar pandas, Polars, DuckDB, Arrow e tecnologias
relevantes como definido em REVISAO_ESTRATEGICA_DADOS.md. Examinar
modelos de tabela, tipos, ausência, precisão, processamento, desempenho,
limites e tratamento de dados não confiáveis.
Antes da visualização, avaliar Matplotlib, Plotly, gramáticas
declarativas e renderizadores adequados. Não impor a visualização a F4c.

### Inteligência artificial — antes de F5/S4 e extensões posteriores

Pesquisar os contratos de inferência e integração local/remota,
execução de modelos (por exemplo Ollama, llama.cpp, Transformers),
SDKs de provedores, ferramentas de saída estruturada, frameworks de
orquestração (por exemplo Pydantic AI, LangChain, Semantic Kernel) e
alternativas mais simples de integração direta. São referências
candidatas, não dependências escolhidas. Avaliar documentação e versão
vigentes na revisão, experimentos sem dados reais e com custos controlados.

- API neutra em relação a modelos/provedores; separar inferência de
  operações determinísticas. IA explícita, nunca necessária para
  executar aritmética, validação ou transformações conhecidas.
- Pedidos estruturados, validação de respostas e schema, tratamento de
  recusas, erros, timeout, cancelamento, limites de entrada/saída e
  resultados parciais. Distinguir resultado desconhecido de sucesso.
- Portabilidade local/remote, privacidade, autorização para egress,
  dados sensíveis, prompt injection, separação de instruções/dados,
  ferramentas com autoridade delimitada e validação fora do modelo.
  Não habilitar ferramentas/efeitos implícitos. Segredos não entram
  em logs, fixtures ou replay por padrão.
- Comparar chamadas simples e composição avançada, streaming/batch
  quando necessário, cache/proveniência, custo/latência, retries
  somente quando a semântica permitir. Cancelamento não garante
  interrupção remota; não repetir operação com efeito/custo incerto.
- Avaliar datasets de referência versionados e casos adversariais,
  métricas específicas (ex.: classificação: precisão/recall,
  cobertura, confusão por classe, fallback, robustez), variação entre
  execuções e modelos, além de custo e qualidade. Contrato de
  fake/replay determinístico offline; resultado de modelo real
  documentado, não presumido. Nenhuma chamada paga sem consentimento.
- Registrar em ADR os ganhos em relação às alternativas, limitações e
  controles; preservar F5 e E07/E10 existentes.

### Consumo de APIs externas — antes de HTTP/network (F6b ou gate respectivo)

Estudar clientes e ecossistemas usados em Python, Rust, Go,
JavaScript/TypeScript e outras linguagens; padrões HTTP, JSON,
OpenAPI, autenticação, paginação, streaming, retries, cache e
idempotência. Referências candidatas incluem Requests/httpx, reqwest,
Fetch, Go net/http. Comparar ergonomia com controle avançado e
tratamento de erros. Testes inicialmente em servidores locais/fake.

- Tipos e contratos de requisição/resposta, distinção status/transport
  error, resposta malformada, timeout, backpressure, limites de bytes,
  conexão e concorrência; observabilidade sem dados sensíveis.
- Autorização explícita de rede por destino/operação, TLS, DNS/redirect
  e SSRF (inclusive endereços locais/privados e rebinding), credenciais,
  proxy e cabeçalhos; nenhuma permissão implícita pelo cliente.
- Dry-run/fake/replay sem chamadas reais nem fallback. Idempotência
  e reexecução somente quando permitidas pelo contrato. Não assumir
  que GET é sempre livre de efeitos.

### Construção de APIs e aplicações web — antes de expor servidor

O autor deseja construir APIs de alta qualidade na própria Absoluta e
validar a linguagem por aplicações práticas, incluindo um ERP web.
Consumir uma API externa não equivale a construir um servidor.
O autor aprovou em 26/12/2026 a trilha F6c–F6h como caminho principal
para software backend, separada de F6b. Ver [ROADMAP_BACKEND.md](ROADMAP_BACKEND.md).
Pesquisar e homologar contratos, sintaxe, escopo e métricas por etapa.
Não antecipar implementação, framework ou cronograma.

Pesquisar frameworks e arquiteturas como FastAPI, Flask, Django REST
Framework, Axum, Actix Web, Go net/http, ASP.NET Core e alternativas
relevantes, além de HTTP/REST, OpenAPI, padrões de erro, WSGI/ASGI
quando pertinente, modelos de concorrência e deployment. Estudar
acertos e problemas (incluindo falhas de segurança, DX, manutenção,
compatibilidade e observabilidade). A lista é ponto de partida,
não obrigação de replicar ou depender de todas as ferramentas.

- Superfície mínima expressiva para rotas, parâmetros, corpo, respostas,
  schemas, validação e erros; código avançado para middleware,
  dependências e extensão controlada. Contrato tipado e documentação
  que não divirjam do comportamento executado.
- Autenticação/autorização, fronteira de confiança, autorização por
  recurso, CORS/CSRF quando aplicável, validação de entrada,
  serialização, segredos, políticas de acesso, rate limits, prevenção
  de vazamentos e rejeição de pedidos malformados; defaults seguros.
- Separar servidor/host de evaluator e tipos; investigar concorrência,
  cancelamento, isolamento de requests, timeout, limites cumulativos,
  streaming, backpressure, shutdown, logs redigidos e observabilidade.
  Não impor async, threads ou um estilo de arquitetura sem medição.
- Avaliar HTTP semântica e compatibilidade, OpenAPI, testes de contrato,
  testes de integração e carga, latência p50/p95/p99 para amostras
  adequadas, throughput, RAM, erros sob pressão, recuperação e DX.
  Comparar operações equivalentes e cenários reais, inclusive negativos.
- Investigar banco de dados/transações, persistência, migrações,
  autenticação, deploy e manutenção conforme os casos do ERP, em gates
  específicos. Não prometer compatibilidade de produção com Vercel ou
  outro hosting sem validar o modelo de execução; evitar dependência
  obrigatória de plataforma. Se um ERP depender de recurso ausente,
  replanejar pelo requisito comprovado, não por moda.

## Efeito na governança

O responsável pelo projeto revisa e aprova propostas de superfície e
arquitetura baseadas em evidências. A leitura/escrita real continua
bloqueada até seus próprios gates. As próximas comparações acontecem no
momento apropriado, sem interromper a F4b atual nem transformar esta
diretriz em implementação prematura. Não declarar que uma funcionalidade
existe ou é melhor enquanto não tiver sido construída e validada.
