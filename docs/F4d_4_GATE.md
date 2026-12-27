# F4d.4 — Gate de entrada: leitura XLSX

27/12/2026 | planejamento; nenhuma implementação XLSX neste checkpoint.

## Estado e dependências

F4d.1–3 aprovadas localmente no Windows; a matriz F4d.3 observada
teve 907 ativos padrão e 950 experimentais em debug/release, zero
falhas, um ignorado por configuração e exit 0. Commit/push e CI do
checkpoint ainda precisam ser confirmados. Não iniciar integração
XLSX antes desse gate.

## Direção já aprovada

Preservar a representação canônica de tabela e a sintaxe decidida
em [F4d_DECISOES.md](F4d_DECISOES.md). Apenas leitura XLSX com aba
explicitamente indicada; converter a tabela para CSV ou JSON pelos
mecanismos existentes se a futura PoC for aprovada. Não implementar
escrita XLSX, edição de planilhas, cálculo de fórmulas, datas ou
inferências monetárias nesta etapa. Não criar permissões implícitas.

## Pesquisa e PoC

A pesquisa deve preceder a escolha da biblioteca; nenhum fornecedor,
dependência, benchmark ou resultado de segurança é antecipado.

- Comparar candidatas, incluindo Calamine, openpyxl e pandas
  (identificar o engine XLSX efetivamente usado no último caso).
- Levantar comportamento e documentação oficial para tipos, seleção
  de aba, fórmulas e valores cacheados, células ausentes, datas,
  erros, links externos, macros e arquivos criptografados.
- Investigar limites demonstráveis de entrada ZIP, expansão efetiva
  agregada e individual, contagem de entradas, dimensões e células,
  textos e custo de CPU/memória. Metadados não bastam como prova de
  tamanho efetivo. Fixture de expansão deve permanecer pequena e
  controlada; não gerar carga perigosa.
- Verificar licenças, dependências transitivas, advisories e
  compatibilidade Windows/Linux antes de recomendar integração.
- Medir conformidade primeiro, e apenas comparar tempo/memória
  depois de confirmar conteúdo tipado equivalente.
- Começar com PoC isolada sem I/O ambientado no Core, conectividade
  externa, efeito real ou acesso a arquivos do usuário.

## Critérios de saída

Apenas se os limites e rejeições puderem ser demonstrados, integrar
a leitura ao mesmo pipeline de tipos, simulação e autorização,
incluindo preflight dos alvos e journal experimental. Entrada
indevida não deve gerar publicação de saída. Se a segurança de
processamento proposta for insuficiente, manter XLSX indisponível,
documentar a limitação e revisar com o autor; não reduzir o contrato
para forçar homologação.

F4d.5 permanece a etapa de regressão, benchmarks, licenças e aceite
RF11 no recorte comprovado. Não alegar que XLSX está disponível
nem que a linguagem supera outras ferramentas sem evidência.
