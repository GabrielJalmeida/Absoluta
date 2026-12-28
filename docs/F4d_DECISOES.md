# F4d — Decisões de dados estruturados (JSON e XLSX)

Data: 27/12/2026. Direção aprovada pelo autor após o aceite S3 e a CI
#5 verde do commit 3ffbf24. Direção aprovada e integrada incrementalmente: F4d.2 validada em simulação; F4d.3 aprovada localmente no Windows para conversão e execução real experimental; CI #6 verde no commit c140d6d. XLSX: integração pura e sintaxe/simulação aprovadas no Windows; leitura real experimental entregue para validação.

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
3. F4d.3 (Windows aprovado: 907/950 ativos padrão/experimental, debug/release; CI #6 verde (c140d6d)): encoder JSON e conversão CSV/JSON; gate de execução real
   experimental, no-clobber, grants, journal, fixtures e bytes.
4. F4d.4: [pesquisa F4d.4a concluída](F4d_4A_PESQUISA.md), [PoC ZIP/XML isolada F4d.4b aprovada localmente](F4d_4B_POC_XLSX.md), [F4d.4c decoder isolado aprovado no Windows](F4d_4C_DECODER_XLSX.md) (92/92 debug/release, audit exit 0), [F4d.4d.0 integridade física](F4d_4D0_INTEGRIDADE_XLSX.md) aprovada localmente (104/104 debug/release, audit exit 0, perfil e inventário recebidos); [F4d.4d.1](F4d_4D1_CORE_XLSX.md) bridge puro e orçamentos aprovados no Windows (921/964 ativos). [F4d.4d.2](F4d_4D2_SIMULACAO_XLSX.md) análise estática e simulação aprovadas no Windows (938/981 ativos); [F4d.4e](F4d_4E_EXECUCAO_XLSX.md) execução real read-only experimental aprovada no Windows (947/997 ativos padrão/experimental), condicionada à demonstração de
   isolamento e limites. Caso contrário, permanece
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

## Inspeção nativa

Conceito aprovado pelo autor: descobrir colunas, visualizar dados e conhecer abas sem abrir documento em ferramenta externa. Planejada em [F4d.4f](F4d_4F_INSPECAO.md), antes da homologação F4d.5. Palavra inspect aprovada; descoberta por inspect, visualização por show, show columns e show sheets. Núcleo puro F4d.4f.1 aprovado (960/1010 ativos padrão/experimental); F4d.4f.2 sintaxe/simulação aprovadas no Windows (986/1036), leitura textual existente preservada. F4d.4f.3 execução real experimental candidata mediante gate e grants explícitos.
