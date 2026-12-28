# F4d.2 — Leitura JSON tipada e simulação

27/12/2026 | Base: 3ffbf24 + F4d.1 aprovada localmente pelo autor.
Implementação e matriz Windows aprovadas pelo autor. Commit/push c140d6d, working tree limpo e CI #6 Success (6m29s) confirmados pelo autor; lockfiles isoladas CSV/JSON validadas em release offline (1/1 e 19/19).

## Contrato e arquitetura

O exemplo `examples/data/json_simulation.abs` é a mesma operação
do exemplo CSV, trocando apenas a extensão de entrada. Nenhuma nova
palavra-chave, parser de linguagem ou tipo de tabela. O filtro,
len, show e save CSV existentes trabalham sobre a mesma tabela.

- Decoder da PoC validada incorporado em table/json.rs, usando Schema,
  Table, Cell e FiniteFloat existentes. O visitor lê uma linha tipada
  por vez, valida campos, rejeita duplicatas antes de descartar valores
  e materializa colunas canônicas. Não existe segunda tabela em runtime.
- Ordem declarada das colunas, ordem original das linhas e origem dos
  registros preservadas. JSON começa no registro 1, sem cabeçalho.
  Origem de linha válida: byte zero-based do objeto no documento
  original, inclusive BOM, e linha one-based contada por LF (CRLF
  conta uma linha). Erros do parser mantêm categoria e posição
  disponível, sem reproduzir dados de entrada.
- Os limites do Core continuam válidos, inclusive tamanho de entrada,
  linha, célula, campo e profundidade. TableRuntime reserva custo
  conservador antes do decode (contagem de '{' limita capacidade
  mesmo em JSON compacto), incluindo buffer temporário de linha,
  lookup de schema e proveniência. Orçamentos cumulativos e dono
  da sessão são compartilhados com CSV. Não são medições de RAM real.
- ResolvedExprKind e CheckedExprKind preservam ausência ou presença
  de separator como Option<Separator>. A análise de efeitos carrega
  a restrição de cada site (read padrão, read com separator, save
  tabela, efeito não tipado). A chave de cache de preflight inclui
  a restrição; valida todos os caminhos literais possíveis, também
  em ramos não executados, antes de qualquer efeito observável.
- Extensões exatas minúsculas, como no CSV atual. Read tipado aceita
  .csv ou .json somente na simulação; separator explícito (mesmo vírgula)
  exige .csv. A rota real continua limitada a .csv para tabela, e
  o evaluator consulta a prova privada de preflight antes de ler.
  Save de tabela continua exclusivamente .csv. Read/save de texto
  mantêm o contrato anterior, sem interpretar extensão como tipo.
- A simulação utiliza o FileSimulation existente, não lê arquivo
  real. JSON inválido pode ter leitura virtual confirmada, mas
  não cria tabela, nem admite save posterior. Grant faltando,
  extensão incompatível ou caminho não autorizado são recusados
  antes de console, leitura ou reserva de execução real.
- Formula-like Text permanece literal em JSON. Qualquer exportação
  CSV usa a proteção de planilhas existente, sem alterar texto.
  Decoder JSON não aceita null ou estruturas aninhadas.
  Float segue política da PoC; CSV não foi alterado. Sem alegar
  equivalência de todos os tokens numéricos entre os formatos.

## Dependências e lockfile

Core passa a usar serde =1.0.230 e serde_json =1.0.157 com raw_value
(versões já identificadas no inventário F4c.4 e provadas na PoC).
Nenhuma versão nova solicitada. O Cargo.lock raiz não acompanha o ZIP:
cargo check offline sem --locked, uma única vez, deve atualizar a
resolução existente; conferir diff e vigiar qualquer alteração não
esperada de versão. As demais validações usam --locked --offline.
Manter a lockfile separada de tooling/json-poc gerada pelo autor.

## Testes preparados

- json_conformance: 18 casos, adaptação de casos de leitura da PoC,
  origem e filtro, proteção do CSV, ordem canônica.
- json_runtime: 5 casos, orçamento compartilhado, reserva antes
  de parse, não reembolso, JSON compacto e identidade da sessão.
- json_simulation: 10 casos, pipeline JSON -> CSV virtual, tipos e
  efeitos, preflight, caminhos, fixtures, falha no último registro.
- json_simulation_cli: 3 casos, CLI, dados fictícios separados de
  arquivo real, grants e execução direta bloqueada.
- table_file_port: 1 novo caso feature-only, recusa da rota real
  inclusive conjunto de possíveis caminhos com JSON não selecionado.
- table_types: ajuste de assertion de separator explícito, sem
  remover cobertura anterior.
- Repetir depth_cli, table_simulation anterior, adapter_api,
  Clippy nos dois modos e matriz completa após validação direcionada.

Validação posterior no Windows pelo autor:
- Debug e release padrão: 888 aprovados por configuração.
- Debug e release experimental: 925 aprovados por configuração.
- Todas as quatro configurações: zero falhas, um ignorado, exit 0.
  Matriz repetida com os mesmos resultados, não somar testes repetidos.
- Check, Clippy padrão/experimental, alvos JSON e depth_cli aprovados.
- Cargo.lock raiz comprovadamente mudou apenas as arestas serde e
  serde_json do Core. Exemplo JSON -> CSV virtual completo, dois efeitos
  confirmados, saída esperada.
- Commit/push c140d6d e CI #6 Success em 6m29s confirmados posteriormente pelo autor.

Nenhuma promessa de ganho de desempenho. As limitações de simulação
e escrita acima descrevem a F4d.2; a F4d.3 passou no gate local Windows; ver [contrato e evidências](F4d_3_CONVERSAO_JSON.md). CI #6 verde no commit c140d6d.

## Demonstração

```powershell
cargo run --quiet -p absoluta-cli --locked --offline -- simulate examples/data/json_simulation.abs --with examples/simulations/clientes-json.toml;
```

Saída esperada: somente registros 0001 Gabriel e 0003 Ana,
dois clientes ativos, dois efeitos de arquivo virtuais confirmados.
Nenhum arquivo real escrito. F4d.3 só depois de validar F4d.2:
encoder JSON e gate para execução real experimental com os mesmos
grants, no-clobber e journal. XLSX permanece desabilitado.
