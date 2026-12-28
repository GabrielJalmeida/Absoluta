# F4d.4f — Inspeção nativa de documentos

27/12/2026 | Conceito e palavra `inspect` aprovados pelo autor;
implementação incremental após a validação local de F4d.4e.

Objetivo: descobrir a organização e visualizar o conteúdo de documentos
sem abrir um programa externo nem conhecer previamente as colunas.

## Interface aprovada para implementação

```absoluta
inspect clientes from: "entrada/clientes.xlsx"
show clientes sheets
```

Sem sheet, nenhum conteúdo tabular é selecionado implicitamente.

```absoluta
inspect clientes from: "entrada/clientes.xlsx" sheet: "Clientes"
show clientes
show clientes columns
```

```absoluta
inspect clientes from: "entrada/clientes.csv"
show clientes columns
show clientes
```

JSON seguirá o mesmo modelo dentro do perfil de array plano de objetos.
O separador CSV padrão continua vírgula; separator explícito mantém
o contrato de read. A forma de apresentação de estrutura/contagens
além de columns, sheets e preview será decidida separadamente.

Exemplos implementados e aprovados em simulação F4d.4f.2; correção de pilha aprovada no Windows. Execução real experimental aprovada no Windows em F4d.4f.3.

## Contrato

- Não alterar read sem columns (leitura textual) nem read tipado.
- Não adivinhar tipos de CSV; categorias nativas observadas em JSON/XLSX
  não significam tipos de variáveis nem garantem conversão para int/float.
- Prévia de até 10 linhas, 80 bytes UTF-8 por célula, com truncamento
  explícito. Nomes completos, limitados a 128 bytes; campos distintos,
  sem renomear, normalizar ou esconder duplicidades.
- Validar o documento completo sob os limites existentes. Contagens
  referem-se ao conjunto validado, não somente à amostra.
- Não tratar campo ausente como vazio. JSON mantém null explícito;
  JSON vazio [] não fornece colunas. O perfil XLSX permanece denso.
- Listar abas em ordem lexicográfica determinística no núcleo inicial
  (não confundir com a ordem de abas do aplicativo de planilhas).
- O resultado exploratório não é tabela tipada e não aceita filter/save.
- Nenhum efeito físico no núcleo. Na integração real experimental, mesma autorização
  de leitura, budgets cumulativos, simulação e journal já estabelecidos.
  Nunca modificar o arquivo nem ampliar autoridade.
- A renderização deve escapar texto de células, delimitadores e
  controles permitidos (tab, CR, LF) e aplicar orçamento de saída.

## Sequência

1. [F4d.4f.1 — núcleo puro](F4d_4F1_NUCLEO_INSPECAO.md): aprovado no Windows (960/1010 ativos padrão/experimental, zero falhas).
2. [F4d.4f.2 — sintaxe, tipos, análise estática e simulação](F4d_4F2_SINTAXE_SIMULACAO.md): aprovada no Windows (986/1036, zero falhas).
3. [F4d.4f.3 — integração real experimental](F4d_4F3_EXECUCAO_INSPECT.md): autorização, regressão e smoke; validação Windows aprovada (994/1050), CI pendente.
4. F4d.5 — homologação e benchmarks RF11, sem promoção automática.

Não altera a sequência posterior de backend, APIs, automação e IA.
