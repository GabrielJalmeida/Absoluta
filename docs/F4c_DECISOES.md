# F4c — Decisões aprovadas pelo autor

27/12/2026 | base 6763265 | Gabriel José de Almeida, com assistência de IA.
Após comparação documentada em F4c_PROPOSTA.md, o autor aprovou
columns, where, indentação sem chaves/vírgulas e, ao confirmar que
separator é opcional e o padrão é vírgula, aprovou todas as propostas
da revisão da etapa. Esta decisão prevalece sobre sintaxes/escopos
preliminares da proposta e exemplos históricos do plano mestre.

## Contrato de superfície (alvo, ainda não executável)

```abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    int idade
    bool ativo

ativos = filter clientes where ativo == true
show ativos
show len(ativos)
save ativos to: "saida/ativos.csv"
```

Com separador explícito:

```abs
read clientes from: "entrada/clientes.csv" separator: ";" columns:
    text id
    text nome
    int idade
    bool ativo
```

- `columns:` é descrição estática de colunas, em bloco indentado
  de declarações tipo/nome, sem chaves nem vírgulas. `schema` continua
  conceito interno. `fields` é apenas candidato para registros futuros.
- `where` é a forma principal de filtro, com igualdade no primeiro
  incremento. Evoluir a operadores comparativos e lógicos já presentes,
  conforme suas regras de tipos; não construir uma segunda semântica
  de operadores. Deliberar resolução de variáveis externas/colunas,
  colisões de nomes e escopo antes de liberar expressões mais gerais.
- `filter` retorna nova tabela, preservando a original, schema, subset
  e ordem dos registros selecionados. `len` retorna o número de linhas.
- `show` apresenta tabela com preview limitado e total; formato
  determinístico e orçamento de output a definir antes de integrar.
- Separador padrão vírgula, sem adivinhação; configuração explícita
  opcional. PoC aceita um byte de pontuação ASCII (exceto aspas) ou tab.
  Proposta técnica: manter a mesma opção independente para save,
  padrão vírgula, não inferir pelo conteúdo ou pelo read anterior.
- Tipos text, int, float, bool até conclusão da F4c. Inteiro checked
  i64, Float finito com precisão binária e sem conversão implícita;
  moeda exata por centavos int até ADR decimal. Texto não normalizado.
- Header obrigatório, nomes únicos, ordem e largura exatas, sem inferir
  tipos. Texto vazio explícito permitido; não existe null implícito.
  Campo ausente, vazio não-textual, texto numérico inválido, duplicata,
  extra, aspas inválidas e erro em qualquer registro rejeitam leitura.
  Para CSV de uma coluna, uma linha física vazia é ambígua: usar
  `""` para um campo Text vazio. UTF-8/BOM, LF/CRLF, campos entre
  aspas e multiline; rejeitar CR isolado. Não alterar conteúdo.
- Continuar read Text sem columns, e save Text conforme contrato
  existente. Seleção de formato de Table explícita; validar extensão CSV
  na camada de integração, não no decoder puro.
- Escrita completa em memória, limitada, rejeição conservadora de
  fórmula em texto para planilhas (sem alterar entrada), sem overwrite.
  Não há garantia universal contra interpretação de planilhas externas.

## Gate anterior

Autor aprovou encerramento de F4b **no recorte experimental controlado**.
Isso autoriza F4c pura e integração posterior com o adapter experimental
existente, não adoção em build padrão nem publicação. Todos os limites,
grants separados, journal, ressalvas sobre FS e gates de promoção
permanecem. CI #1 verde em Windows e Ubuntu; logs individuais não
acessíveis pelo assistente. Evidências locais/históricas preservadas.

## Próxima atividade

F4c.1: prova de conceito isolada e teste de conformidade; nenhum .abs com
columns/where executa hoje. Somente após compilação, testes e evidência
será tomada decisão sobre incorporar e fixar a dependência no Core.
Ver F4c_1_POC.md.
