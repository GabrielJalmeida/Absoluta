# F4d.4a — Pesquisa XLSX e proposta de contrato
27/12/2026 | Pesquisa e decisão de arquitetura; não é uma implementação.

## Checkpoint
F4d.1–3 versionadas em c140d6d; CI #6 Success em 6m29s segundo a captura do autor. Matriz Windows: 907 padrão / 950 experimental, cada um em debug e release, zero falhas, um ignorado por configuração. XLSX continua indisponível.

## Direção aprovada anteriormente
```absoluta
read clientes from: "entrada/clientes.xlsx" sheet: "Clientes" columns:
    text id
    text nome
    int idade
    bool ativo

ativos = filter clientes where ativo == true
show len(ativos)
save ativos to: "saida/ativos.json"
```
Exemplo de sintaxe-alvo, não executável hoje. A leitura terá aba explícita, tipos explícitos, representação canônica e reaproveitamento de filter, show, len e save CSV/JSON. Sem gravação XLSX, fórmulas, macros ou conexões externas. Não mudar a sintaxe já escolhida nem permissões existentes.

## Evidência comparativa
O harness em tooling/benchmarks/xlsx_reference_probe.py produz 12 planilhas sintéticas pequenas em memória; examina openpyxl 3.1.5 com data_only falso/verdadeiro e pandas 2.2.3 (engine openpyxl) com defaults e dtype=object/no_default_na. Executado em Python 3.12.16/Linux, 48 observações, 4 testes do harness aprovados. Resultados em F4d_4A_REFERENCIAS_RESULTADOS.json. Não é benchmark, comparação com a implementação Absoluta nem prova de segurança.

| Caso | Observação neste ambiente | Consequência proposta |
|---|---|---|
| ID textual 0001 | pandas default converte para inteiro 1; opções explícitas preservam | preservar tipo e zeros |
| Textos NA/NULL | pandas default converte em ausentes; opções evitam | preservar literalmente |
| Fórmula com cache | openpyxl data_only e pandas retornam número cacheado | inspecionar fórmula, nunca confiar no cache |
| Célula ausente vs texto vazio | pandas com opções explícitas colapsa distinção observada | distinguir quando representação permite; rejeitar ambiguidade |
| Cabeçalho duplicado | pandas renomeia id.1 | rejeitar, não renomear |
| Data | interpretada pelas bibliotecas | não converter data em float |
| Dimensões declaradas incorretas | openpyxl read_only limita leitura; pandas testado recupera | validar células reais, não alocar por dimensões |
| Aba ausente | referências recusam | diagnóstico preciso |
| Só cabeçalho | aceito | tabela vazia válida |

São comportamentos observados em configurações específicas, não defeitos gerais atribuídos às bibliotecas. Calamine não foi executada nesta pesquisa. Sem Rust toolchain no ambiente de pesquisa; a PoC Rust ainda precisa ser escrita e testada.

## Arquitetura candidata
XLSX é um pacote ZIP de partes XML inter-relacionadas. A porta de arquivos atual entrega texto UTF-8; XLSX requer caminho binário bounded separado, futuramente, sem criar tipo binário público. Não extrair arquivos para disco. Não consumir caminhos internos como caminhos do host.

Calamine fornece leitor XLSX e acesso célula a célula; o teto interno de materialização de 100 milhões de células é muito maior que os limites atuais da tabela Absoluta. Uma API de leitura genérica não prova os invariantes da linguagem. Candidatas: zip + quick-xml para inspeção e decoding incremental bounded; Calamine como referência e possível leitor após prova de equivalência da inspeção e leitura, sem materialização irrestrita. Se a API não preservar a evidência (tipo real, fórmula, ausência, coordenadas) ou o orçamento, preferir decoder de eventos restrito usando bibliotecas já maduras, não reimplementar ZIP/XML. Nenhuma dependência foi selecionada ou incorporada ao workspace.

### Propostas a aprovar antes da PoC
- Só XLSX regular, uma aba nomeada explicitamente, cabeçalho exatamente igual ao esquema em nomes e ordem. Sem adivinhar formato, tipo, área ou cabeçalho.
- Text somente célula originalmente textual; preservar zeros e NA/NULL. Bool somente célula booleana. Int somente número integral dentro de +/-999999999999999 (15 dígitos, recorte conservador para intercâmbio Excel). Float somente número finito; não prometer precisão decimal exata. Sem coerção de texto, sem conversão por aparência.
- Provisoriamente recusar fórmulas em qualquer aba, inclusive fórmula com valor cacheado, erros de célula, datas/horas e estilos monetários/percentuais/numéricos ambíguos. Aceitar inicialmente formatos numéricos gerais/simples comprovados. Célula ausente ou vazia ambígua é erro; texto vazio explicitamente representado e validado é permitido. Sem linhas descartadas silenciosamente.
- Rejeitar macros, criptografia, links externos, partes/relacionamentos externos, DTD/entidades externas e variantes de pacote ainda não compreendidas. Não executar nada da planilha. Rejeitar coordenadas inválidas/duplicadas, dimensões incompatíveis e referências inconsistentes; não usar dimensões como tamanho de alocação. Validar caminhos de parte, entradas duplicadas e integridade do pacote. Decisões conservadoras de escopo, não garantia de segurança conquistada.

### Orçamentos candidatos
| Recurso | Teto inicial proposto |
|---|---:|
| Arquivo comprimido | 1 MiB |
| Parte descomprimida | 2 MiB |
| Soma efetiva descomprimida | 8 MiB |
| Partes ZIP | 128 |
| Abas | 32 |
| Profundidade XML | 64 |
| Eventos XML (agregado) | 1.000.000 |
| Linhas de dados na tabela selecionada | 10.000 |
| Colunas | 128 |
| Células na tabela | 131.072 |
| Campo textual | 64 KiB UTF-8 |

Reutilizar limites de tabela existentes e confirmar unidades/cotas reais no Core antes da integração. Os limites ZIP/XML são propostas, não evidências. Contabilizar expansão efetiva enquanto lê, sem confiar em metadados; limites de leitura/CPU, shared strings, coordenadas e referências devem ser testados no pacote inteiro. Fixture de expansão pequena e controlada. Não gerar carga perigosa. Se não for possível demonstrar os limites, manter XLSX fechado.

## Gate incremental
- F4d.4b: PoC Rust isolada; limites de container ZIP/XML, licenças, advisories e checks, rejeições controladas.
- F4d.4c: decoder tipado, corpus de células, cabeçalho, formatos, fórmulas, dimensões, equivalência com representação canônica.
- F4d.4d: integração do pipeline, porta binária bounded e simulação, sem efeitos reais.
- F4d.4e: execução real somente experimental, grants, no-clobber, journal, smoke e CI Windows/Linux, após revisão.
- F4d.5: homologação RF11, regressão e benchmarks semanticamente equivalentes.

## Referências para decisão técnica
- [Openpyxl: carregamento e data_only](https://openpyxl.readthedocs.io/en/stable/tutorial.html#loading-from-a-file)
- [Openpyxl: dimensões em read-only](https://openpyxl.readthedocs.io/en/stable/optimized.html)
- [Openpyxl: segurança XML](https://openpyxl.readthedocs.io/en/stable/)
- [Pandas: read_excel, dtype, NA e engines](https://pandas.pydata.org/docs/reference/api/pandas.read_excel.html)
- [Calamine 0.41.0](https://docs.rs/calamine/0.41.0/calamine/)
- [Calamine: leitor de células XLSX](https://docs.rs/calamine/0.41.0/calamine/struct.XlsxCellReader.html)
- [Calamine: código-fonte e limites](https://docs.rs/calamine/0.41.0/src/calamine/lib.rs.html)
- [Zip](https://docs.rs/zip/latest/zip/)
- [Quick-xml](https://docs.rs/quick-xml/latest/quick_xml/)
- [Microsoft: limites Excel e precisão](https://support.microsoft.com/en-us/office/excel-specifications-and-limits-1672b34d-7043-467e-8e27-269d656771c3)
- [Microsoft: estrutura SpreadsheetML](https://learn.microsoft.com/en-us/office/open-xml/spreadsheet/structure-of-a-spreadsheetml-document)
- [RustSec](https://rustsec.org/advisories/), reavaliar versões exatas e transitivas da PoC; nenhum audit do futuro lockfile foi realizado.

Nenhuma alegação de superioridade de performance, segurança absoluta ou homologação XLSX. A escolha final de versão e dependências fica condicionada à PoC.
