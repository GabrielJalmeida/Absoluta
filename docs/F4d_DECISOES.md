# F4d — Decisões de dados estruturados (JSON e XLSX)

Data: 27/12/2026. Direção aprovada pelo autor após o aceite S3 e a CI
#5 verde do commit 3ffbf24. Direção aprovada e integrada incrementalmente: F4d.2 validada em simulação; F4d.3 aprovada localmente no Windows para conversão e execução real experimental; CI do checkpoint ainda pendente. XLSX segue indisponível.

## Experiência de uso

O formato é determinado pela extensão do caminho, sem heurística sobre
conteúdo e sem alterar a semântica de read, filter ou save. O schema
continua explícito por meio de columns: mesmas colunas e tipos da F4c,
sem chaves adicionais em torno do bloco.

```abs
read clientes from: "entrada/clientes.json" columns:
    text id
    text nome
    int idade
    bool ativo

ativos = filter clientes where ativo == true
save ativos to: "saida/ativos.csv"
```

A conversão no outro sentido usa read de CSV e save cuja extensão é
.json; não introduzir uma função convert redundante. O separador CSV
continua vírgula por padrão; separator é opção própria de CSV, não de
JSON ou XLSX. A ordem e os tipos da tabela permanecem os mesmos.

JSON: apenas array de objetos scalars com os campos declarados.
Ordem de registros preservada; ordem das chaves de entrada não
significativa; saída determinística na ordem de columns. Campos
faltando, extras, duplicados (inclusive nomes escapados), null,
arrays/objetos aninhados, valores incompatíveis e coerções implícitas
são recusados. Array vazio preserva o schema conhecido. Sem inferência
do formato, dos tipos, de datas ou de valores ausentes.

XLSX: leitura somente, com sheet explícito, nunca primeira aba
implícita. Sintaxe candidata aprovada no âmbito da direção F4d:

```abs
read clientes from: "entrada/clientes.xlsx" sheet: "Clientes" columns:
    text id
    text nome
    int idade
    bool ativo
```

Não salvar XLSX na F4d. Não calcular fórmulas nem confiar em valores
cacheados que escondam fórmulas; não carregar macros, links, conexões
externas ou planilhas criptografadas. Não interpretar formatação como
tipo: por exemplo, um ID textual deve ser armazenado como texto,
não convertido de uma célula numérica formatada com zeros. Datas,
valores de erro e células ausentes exigem política explícita; nesta
fase, rejeitar o que não representa o schema aprovado.

## Sequência e gates

1. F4d.1: estudo E06 e PoC JSON pura separada; aprovada em
   conformance debug/release (19/19), Clippy e fmt Windows. XLSX tem apenas contrato de
   pesquisa nesta entrega; sua PoC específica precede sua integração.
2. F4d.2 (Windows aprovado: 888/925 ativos padrão/experimental, debug/release): decode JSON para a representação de tabela canônica, sem
   segundo runtime; análise estática, simulação, orçamentos
   cumulativos, efeitos e diagnósticos. Não ligar I/O real por atalho.
3. F4d.3 (Windows aprovado: 907/950 ativos padrão/experimental, debug/release; CI pendente): encoder JSON e conversão CSV/JSON; gate de execução real
   experimental, no-clobber, grants, journal, fixtures e bytes.
4. F4d.4: [pesquisa/PoC XLSX](F4d_4_GATE.md) e integração read-only apenas se o
   isolamento e limites forem demonstrados. Caso contrário, permanece
   desabilitado e a decisão é revisada com o autor.
5. F4d.5: regressão completa, comparação com alternativas, CI
   Windows/Linux, licenças e evidências, aceite RF11 no recorte
   liberado. F5 após gate.

A política de permissões atual não muda. Nenhum efeito de arquivos
em build padrão; nenhum grant implícito; check não executa programa;
simulate usa fixtures. O gate de publicação e o desenvolvimento
backend/IA/API previstos no plano permanecem independentes.

Detalhes de conversão numérica, sanitização e limites experimentados
na F4d.1 estão em [F4d_1_POC_JSON.md](F4d_1_POC_JSON.md).
