# F4d.5a — Homologação dos dados estruturados

Data: 27/12/2026. Entrada aprovada localmente no Windows: F4d.4f.3.
A fase continua experimental; não torna o filesystem padrão, nem
acrescenta formatos, permissões, dependências Rust ou sintaxe.

## Evidências recebidas

| Configuração | Ativos aprovados | Falhas | Ignorados | Exit |
|---|---:|---:|---:|---:|
| Debug padrão | 994 | 0 | 1 | 0 |
| Release padrão | 994 | 0 | 1 | 0 |
| Debug experimental | 1050 | 0 | 1 | 0 |
| Release experimental | 1050 | 0 | 1 | 0 |

Os perfis repetem os mesmos testes; não somar como casos únicos.
O teste ignorado não é declarado aprovado. Check, fmt --check,
Clippy nos dois modos, build release experimental e smoke aprovados,
conforme logs do autor. Audit no lockfile raiz: 75 dependências,
1695 advisories carregados, exit 0. CI cumulativa ainda pendente.

## Protocolo F4d.5a-v1

- 100, 1000 e 10000 registros sintéticos: mesmos identificadores com
  zeros à esquerda, nomes Unicode, idades inteiras e booleanos.
- JSON compacto gerado deterministicamente; XLSX usa os bytes
  writer_100/1000/10000 já validados na PoC física (duas abas).
- Leitura integral tipada, validação de todos os registros, seleção dos
  ativos, CSV novo. Oráculo independente construído pela fórmula da
  fixture; compara conteúdo e tipos, ordem, contagem, bytes UTF-8
  exatos e preservação integral da entrada em todas as amostras.
- Comparar JSON com json da biblioteca padrão Python e XLSX com
  openpyxl read-only, pandas com engine openpyxl explicitamente
  fixado e binding Python do Calamine. Os adapters de referência são
  wrappers de benchmark; não equivalem à semântica de autorização,
  framing ZIP, limites e journal da Absoluta. Não medem o desempenho
  máximo da biblioteca/linguagem em todas as suas modalidades.
- Inspect separado por formato CSV/JSON/XLSX: validar o conteúdo
  completo, listar colunas, apresentar dez linhas, conferir stdout
  exato e journal exclusivamente de leitura. CSV não presume tipos.
  Não comparar essa operação com head de biblioteca (sem validação
  equivalente). As medições são internas à Absoluta.
- 27 grupos: 18 de conversão (seis combinações formato/engine por
  tamanho) e nove de inspeção. 27 aquecimentos, 189 amostras de
  tempo, 27 passes de memória quando --memory e quatro probes
  de documento malformado (JSON chave duplicada no último registro,
  XLSX stream com sufixo; conversão e inspect). Probes exigem código
  e diagnóstico específicos, nenhum output, origem preservada e
  journal stopped sem tentativa de escrita.
- Ordem dos grupos embaralhada por semente fixa, cada amostra cria
  projeto temporário e journal novo. Init/status ficam fora do tempo;
  init_ms é registrado. Execução medida inclui startup, imports,
  leitura, validação, filtragem, serialização, I/O e, na Absoluta,
  trabalho do journal. Não é microbenchmark de parser, nem medição
  de cache frio garantida.
- Memória: passes independentes, soma RSS amostrada da árvore de
  processos (páginas compartilhadas podem ser contadas mais de uma
  vez, picos entre amostras podem escapar). Sem estimar RSS ausente.
  Thread env segue F4c.5; não garante limitação de todas as bibliotecas.
- Versões dos pacotes e hashes do binário, harness, worker, fixtures
  e saídas registrados no relatório JSON. O processo não instala
  pacotes nem baixa arquivos. Um erro impede marcar relatório completo;
  nenhuma amostra inválida entra na mediana.
- Reaproveita o harness F4c.5 somente para subprocessos e amostragem.
  Não altera os resultados e arquivos de benchmark CSV anteriores.

Referências oficiais das opções utilizadas (os números de versão da
execução constarão no relatório):
- [openpyxl: load_workbook](https://openpyxl.readthedocs.io/en/stable/api/openpyxl.reader.excel.html)
- [pandas: read_excel](https://pandas.pydata.org/pandas-docs/stable/generated/pandas.read_excel.html)
- [python-calamine: API de leitura de workbook](https://github.com/dimastbk/python-calamine)

## Validação e próximos passos

Testes Python do harness (9/9) passaram na preparação. Smoke de
referências Python disponível no ambiente de preparação: json stdlib,
openpyxl e pandas/openpyxl, nove grupos, cada um com um aquecimento,
uma amostra e uma passagem de memória; todas as saídas validadas.
Calamine e o binário experimental Rust não estão disponíveis nesse
ambiente. Essa execução parcial não é aceite nem ranking.

No Windows, criar ambiente Python isolado com pandas, openpyxl,
python-calamine e psutil, executar os testes e o harness com
--require-all --memory, sobre o executável experimental release
recém-compilado. Entregar o JSON completo. Além disso, exportar
cargo metadata raiz all-features com nomes, versões, licenças e
origem para revisar licenças/redistribuição. O audit já recebido
não substitui o inventário nem prova ausência de vulnerabilidades.

F4d.5: avaliar evidências, casos de rejeição e limitações da cobertura.
O autor decidiu acrescentar F4d.6 antes do aceite RF11; o checkpoint
integral e CI Windows/Linux permanecem pendentes. Só após os gates
apropriados iniciar F5; nenhum benchmark promove filesystem experimental.

Não antecipar superioridade universal, compatibilidade externa de
qualquer XLSX, segurança absoluta, ou abertura do repositório.

## Resultado recebido

Relatório completo e inventário recebidos; 27 grupos, 189 amostras, 27 aquecimentos, 27 RSS e quatro probes confirmados. Ver [parecer e evidência](F4d_5_PARECER.md). Por decisão do autor, F4d.6 profiling e otimização precedem aceite RF11 e CI.
