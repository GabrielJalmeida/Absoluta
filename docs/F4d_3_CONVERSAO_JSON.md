# F4d.3 — Escrita JSON e conversão de formatos

27/12/2026 | F4d.2 aprovada localmente | F4d.3 aprovada no Windows; commit/push c140d6d e CI #6 Success (6m29s) confirmados.

## Contrato

```abs
read clientes from: "entrada/clientes.csv" columns:
    text id
    text nome
    int idade
    bool ativo
ativos = filter clientes where ativo == true
save ativos to: "saida/ativos.json"
```

Inverter as extensões converte JSON em CSV. Também se admite salvar
tabela JSON em JSON e CSV em CSV. Não há tipo JSON dinâmico:
a declaração columns continua obrigatória para leitura tipada. Text,
Int, Float finito e Bool são preservados; JSON compacto UTF-8 sem BOM
ou newline final, chaves em ordem do schema, linhas em ordem de entrada.
Array vazio é `[]`; a reimportação exige schema explícito. CSV usa vírgula
na saída; separator é opção exclusiva da leitura CSV. Extensões exatas
minúsculas; sem sniffing, sem XLSX, sem objetos aninhados ou null.
IDs textuais mantêm zeros. Números Int são i64; consumidores externos
que só representam binary64 podem arredondar inteiros grandes.
Não há conversão monetária ou de datas. Texto semelhante a fórmula é
literal em JSON; exportá-lo para CSV continua recusado pela regra existente.

## Arquitetura e limites

- Encoder sobre Cell e Table existentes, sem árvore JSON genérica.
  Serialização por serde, com buffer limitado; nenhum byte parcial
  retornado no erro. Nenhuma dependência nova nesta etapa.
- Mesma sessão TableRuntime; orçamentos cumulativos de operações,
  trabalho, bytes materializados/de entrada/de saída e previews. O
  trabalho da escrita inclui custo proporcional a chaves repetidas.
  Saída JSON pode crescer em relação ao CSV; limite de 1 MiB por
  documento e limite cumulativo, compartilhado com CSV. Não se promete
  consumo físico de memória igual ao orçamento lógico.
- Formato e separator verificados conservadoramente em todos os
  caminhos possíveis, antes de efeitos, e novamente no runtime.
- A simulação é virtual. O build real exige feature experimental-files,
  journal inicializado e grants explícitos de leitura e escrita.
  Política é teto, não grant. O código de publicação física não muda:
  write_new, proteção no-clobber, contenção e evidências anteriores.
  Entrada malformada ou excesso na serialização não admite escrita.
  Escrita recusada pelo adapter registra falha conhecida quando aplicável;
  não há retry automático. Não é transação de todo o script.
- Build padrão continua bloqueando execução real com arquivos.
  Nenhuma mudança na sintaxe de read/save ou na interface de permissões.

## Verificação e gate

Cobertura adicional implementada: 9 casos json_encode, 4 novos json_runtime,
5 novos json_simulation, substituição do caso de bloqueio provisório em
table_file_port por 2 casos do novo contrato, 6 casos adapter_api e smoke
CSV -> JSON / JSON -> CSV. Retém os casos anteriores de erros, limites,
controle de acesso e regressão de pilha. O teste da antiga proibição
de save JSON passa a testar extensões não admitidas. Testes executados no Windows pelo autor, com logs compartilhados.
CI Windows/Linux do checkpoint ainda exigida.

```powershell
cargo run --quiet -p absoluta-cli --locked --offline -- simulate examples/data/csv_to_json.abs --with examples/simulations/csv_to_json.toml;
```

Saída virtual observada: Clientes ativos: 2, uma leitura e uma escrita
confirmadas; nenhum efeito real. O smoke de CI usa diretórios temporários
e dados sintéticos para comprovar bytes, denial, no-clobber e journal.

## Resultado local — 27/12/2026

| Validação | Resultado observado |
|---|---|
| json_encode | 9/9 |
| json_runtime | 9/9 |
| json_simulation | 15/15 |
| table_file_port (experimental) | 6/6 |
| adapter_api (experimental, release) | 44/44 |
| depth_cli | 3/3 |
| json_simulation_cli | 3/3 |
| Total direcionado (sem repetir comandos) | 89/89 |
| cargo fmt, cargo check | Concluídos sem erro |
| Clippy padrão e experimental com -D warnings | Aprovado |
| Build release experimental | Aprovado |
| smoke_files.py | 4 grupos PASS, todas as verificações aprovadas |
| simulate CSV → JSON | complete; Clientes ativos: 2; 2 operações virtuais confirmadas |

| Matriz workspace offline | Aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 907 | 0 | 1 | 0 |
| Release padrão | 907 | 0 | 1 | 0 |
| Debug experimental | 950 | 0 | 1 | 0 |
| Release experimental | 950 | 0 | 1 | 0 |

Duas rodadas da matriz produziram os mesmos resultados; as contagens
não representam testes distintos entre configurações. O smoke real
confirmou leitura/escrita, CSV tipado, conversão CSV/JSON, recusa
sem grant, bytes exatos, no-clobber, diário e arquivamento explícito.
O teste ignorado não é contabilizado como aprovado. Não se infere
homologação Linux, segurança geral ou ganho de performance desses logs.

**Gate F4d.3 aprovado.** Consolidação F4d.1–3 no Git (c140d6d) e CI #6 Success em 6m29s confirmadas. [F4d.4a](F4d_4A_PESQUISA.md) pesquisa concluída.
Preservar lockfile raiz e revisar lockfiles separadas das PoCs após
a integração das dependências serde e serde_json no Core. Não
promover experimental-files. XLSX somente após pesquisa/PoC próprias,
limites comprovados e leitura explícita de sheet.
