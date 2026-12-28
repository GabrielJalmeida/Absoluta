# F4d.4d.0 — Integridade física antes da integração XLSX

27/12/2026 | Entrega para validação. A PoC permanece isolada.

## Entrada comprovada

Log Windows F4d.4c: 10 testes unitários + 33 conformance + 49 decoder
tipado = 92/92, separadamente em debug e release, nenhum ignorado.
Fmt, Clippy com warnings como erros, cargo audit (37 crates informadas)
exit 0. Ainda não foram recebidos inventário de licenças, perfil de
recursos Rust nem validação Linux da PoC. Último checkpoint versionado
comprovado: c140d6d, CI #6 verde.

## Por que este checkpoint

A leitura anterior prova tamanho efetivo e espera o CRC do leitor ZIP,
mas não demonstra que cada stream DEFLATE termina exatamente no fim
da faixa comprimida declarada. Isso importa mesmo quando a saída
descomprimida e seu CRC são corretos.

Com uma planilha pequena escrita por XlsxWriter 3.3.5, foram criadas
três mutações controladas na entrada de uma única parte, mantendo
metadados e posições do ZIP consistentes. Python zlib, usando
decompressobj(-15), confirmou independentemente:

| Mutações | Saída com tamanho original | CRC original | EOF real | Bytes não consumidos |
|---|---|---|---|---|
| Sufixo de 1 byte | sim | sim | sim | 1 |
| Segundo stream concatenado | sim | sim | sim | 7 |
| Retirada do último byte | sim | sim | não | 0 |

Este experimento não prova que a versão Rust anterior aceita tais
arquivos; demonstra a necessidade de testar a propriedade explicitamente.

## Implementação

- O envelope ZIP32 já comprovado delimita o slice comprimido e coleta
  método e CRC do registro central, preservando a verificação dos
  metadados locais e a verificação de consistência pela biblioteca zip.
- Stored continua usando leitura limitada. Deflate usa o mesmo backend
  da dependência zip (flate2/zlib-rs), API de decompression stream,
  exigindo StreamEnd, total_in igual ao comprimento comprimido e
  total_out efetivo igual a size. A função aborta caso não haja progresso.
- Buffer de 8 KiB e margem de um byte para detectar excedente; contabiliza
  bytes realmente produzidos por parte e pacote. Não faz segunda
  descompressão nem altera os limites aprovados. Valida CRC32 no conteúdo
  efetivamente decodificado antes de XML. CRC não é assinatura criptográfica.
- A PoC passa a declarar diretamente flate2 = 1.2.0 e crc32fast = 1.5.6,
  versões já observadas no fetch anterior; estas duas entradas exigem
  atualização do grafo do Cargo.lock isolado. Não alterar a lockfile
  principal; verificar o diff isolado e reprovar mudanças não justificadas.
- A API de alto nível e a sintaxe aprovada permanecem as mesmas. Nenhum
  acesso real, efeito de host, arquivo extraído ou dependência do Core.

Referências da API: [Decompress](https://docs.rs/flate2/latest/flate2/struct.Decompress.html),
[Status](https://docs.rs/flate2/latest/flate2/enum.Status.html),
[crc32fast](https://docs.rs/crc32fast/latest/crc32fast/).
As páginas específicas da versão 1.2.0 não estavam acessíveis pela
pesquisa desta sessão; o Cargo local confirmará a API da versão fixada.

## Corpus e recursos

4 planilhas válidas, de segundo produtor (XlsxWriter 3.3.5, sem
reescrever suas partes XML) com 1/100/1000/10000 linhas de dados,
e 3 mutações pequenas derivadas da primeira. Openpyxl 3.1.5 verificou
independentemente cada linha e suas quatro colunas tipadas, preservando
zeros à esquerda, Unicode e booleanos. A geração repetida obteve
SHA-256 idênticos; nenhum dado do autor.

| Dados | Bytes XLSX | Expansão agregada | Maior parte |
|---:|---:|---:|---:|
| 1 | 5.823 | 14.213 | 6.994 |
| 100 | 7.932 | 30.311 | 14.781 |
| 1000 | 26.321 | 182.429 | 147.997 |
| 10000 | 210.120 | 1.757.447 | 1.534.013 |

As planilhas positivas respeitam os caps anteriores de entrada,
expansão, parte, células e linhas; nenhum arquivo deliberadamente
grande. Há 5 novos testes unitários de framing e 7 de integração
(consumo exato e compatibilidade do corpus). Esperados: 104 testes
por configuração se toda a PoC compilar e passar. Não executados
nesta sessão por indisponibilidade do toolchain Rust.

O exemplo de perfil mede wall time de decode (guard + decoder) em sete
amostras por corpus, reportando mediana e verificando todos os dados
tipados depois de cada medição. Não mede I/O, pico de memória, CPU
isolada nem compara ferramentas. Não concluir superioridade.
Revisão de limites: retenção de XML limitada a 8 MiB, mais input
até 1 MiB, buffer de descompressão, recursos da biblioteca, tabelas,
strings, atributos temporários, contagem de células e limite de
eventos nos dois passes. Esses limites não são uma garantia de RSS
nem tempo máximo. O perfil e a medição de memória da F4d.5 devem
confirmar o custo, e os orçamentos cumulativos de runtime devem ser
cobrados antes de habilitar efeitos reais.

## Validação (raiz do repositório)

```powershell
cargo check --manifest-path tooling/xlsx-poc/Cargo.toml --offline;
git diff -- tooling/xlsx-poc/Cargo.lock;
cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
cargo clippy --manifest-path tooling/xlsx-poc/Cargo.toml --all-targets --locked --offline -- -D warnings;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --quiet;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --quiet;
cargo run --manifest-path tooling/xlsx-poc/Cargo.toml --example profile --release --locked --offline --quiet;
cargo audit --file tooling/xlsx-poc/Cargo.lock; $LASTEXITCODE;
$metadata = cargo metadata --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --format-version 1 | ConvertFrom-Json;
$metadata.packages | Sort-Object name,version | Select-Object name,version,license | Format-Table -AutoSize;
```

Se uma caixa de teste falhar, não remover o caso nem relaxar o
contrato. Nenhum resultado Rust presumido. Se metadata indicar pacote
ainda ausente no cache, executar cargo fetch --manifest-path
tooling/xlsx-poc/Cargo.toml --locked e repetir. Depois do inventário,
perfil e validação, promover codec à infraestrutura pura com
proveniência de linha da aba, schema canônico e sem conversão
intermediária. A próxima etapa acrescentará sintaxe estática e
simulação somente após esse gate; filesystem real continua
condicionado a autorização, journal e CI Windows/Linux.

## Homologação Windows recebida em 27/12/2026

F4d.4d.0: 15 + 33 + 7 + 49 = **104 testes ativos** em cada
configuração debug/release, zero falhas e zero ignorados; ambos
repetidos com sucesso. Check, fmt e Clippy aprovados. Cargo audit
isolado retornou exit 0, consultando a base de 1695 advisories
informada e 37 dependências. O inventário de licenças foi recebido
e está registrado em [F4d_4D0_INVENTARIO.tsv](F4d_4D0_INVENTARIO.tsv);
a ausência de achados no audit não é garantia universal de segurança
nem comprova conformidade legal. O pacote próprio não informa
license no manifesto. Revisar obrigações e licença do projeto
antes de distribuição; inventário completo do workspace integrado
ainda será necessário.

Medianas observadas (sete amostras em cada execução independente):

| Linhas | Bytes comprimidos/expandidos | Eventos do guard | Mediana A (ms) | Mediana B (ms) |
|---:|---:|---:|---:|---:|
| 100 | 7932/30311 | 3223 | 1.204 | 1.335 |
| 1000 | 26321/182429 | 27523 | 8.565 | 8.420 |
| 10000 | 210120/1757447 | 270523 | 83.282 | 76.305 |

Perfil apenas do decoder isolado em release no Windows do autor,
sem I/O nem medição RSS; não permite afirmar superioridade sobre
outra implementação. Gate local de integridade aprovado, suficiente
para iniciar [integração pura F4d.4d.1](F4d_4D1_CORE_XLSX.md);
nenhum novo efeito real autorizado. Linux/CI e gates de execução
continuam pendentes.
