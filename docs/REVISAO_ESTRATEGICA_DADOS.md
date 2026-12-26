# Diretriz aprovada — revisão estratégica de dados e visualização

26/12/2026. Gabriel José de Almeida solicitou que, no momento
apropriado, sejam pesquisadas, analisadas e verificadas as
decisões antes de construir as funcionalidades de dados e
visualização. Preservar o plano mestre e o trabalho atual de F4b;
esta é uma diretriz de revisão, não uma escolha de engine, sintaxe,
biblioteca, licença ou nova fase de implementação.

A diretriz geral foi ampliada pelo autor em 26/12/2026 para IA,
consumo de APIs e construção de APIs/servidores, além de dados
e visualização. Ver [REVISAO_ESTRATEGICA.md](REVISAO_ESTRATEGICA.md).

## Antes de F4c: revisão comparativa de dados

- Investigar pandas, Polars, DuckDB, Arrow e outras referências
  relevantes, com documentação oficial, exemplos reais, testes
  e versões registradas. Comparar também integração com Rust e
  custo de dependências/empacotamento.
- Avaliar ergonomia, schema, valores ausentes, conversões,
  identificadores, locale, precisão, erros e proveniência.
  Confrontar as próprias decisões da Absoluta com casos reais.
- Examinar processamento colunar, operações preguiçosas, filtros
  e projeções, execução em lotes, memória e possibilidade de
  engine interna intercambiável; não impor isso ao MVP sem
  evidência. Segurança/limites do host prevalecem.
- Prototipar a superfície simples e avançada do mesmo contrato.
  Mostrar alternativas para aprovação do autor; nenhuma sintaxe
  como filter where ou schema novo é aprovada por este registro.
- Benchmark reproduzível com resultados semanticamente iguais:
  CSV fictício/desidentificado, pequenos arquivos e tamanhos maiores
  dentro de limites declarados, filtros, projeções e agrupamentos
  onde disponíveis; registrar hardware, cold/warm start, tempo,
  pico de memória, configuração e versões. Separar custos de
  conversão, importação, execução e serialização.
- Decidir em ADR (alternativas, evidências, limites e tradeoffs).
  Não alegar superioridade universal, nem competição em funções
  que ainda não foram implementadas. Não construir motor próprio
  somente por ser próprio; reaproveitar bibliotecas adequadas se
  preservarem contratos, licenças e segurança.

## Antes de implementar visualização

Quando o roadmap e o autor autorizarem esse escopo, investigar
Matplotlib, Plotly, gramáticas declarativas (Vega-Lite/Altair) e
bibliotecas Rust adequadas. Comparar facilidade inicial,
personalização avançada, interatividade, acessibilidade,
renderização/exportação, dependências, desempenho e segurança dos
dados. Separar o modelo de descrição do gráfico do renderer e das
capacidades externas. Toda sintaxe de gráfico é proposta até
aprovação e validação. Não inserir visualização como requisito
novo de F4c.

## Critério de sucesso

Melhorar em métricas e casos explicitamente medidos, sem sacrificar
correção ou controle por atalho sintático. A pesquisa deve evitar
reproduzir convenções por hábito, mas também evitar reinventar
mecanismos maduros sem benefício demonstrado. O usuário não precisa
aprender complexidade interna para usar o modo simples; o modo
avançado preserva controle quando necessário.
