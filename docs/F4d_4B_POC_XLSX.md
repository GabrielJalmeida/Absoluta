# F4d.4b — PoC isolada de inspeção ZIP/XML

27/12/2026 | Validação Windows observada: 39/39 debug e release, Clippy limpo. Audit isolado confirmado posteriormente (exit 0 em F4d.4c); CI/Linux e integração pendentes.

## Entrada
O autor aprovou o recorte de F4d.4a (leitura XLSX, aba explícita, tipos estritos, sem fórmulas, sem macros, sem links externos, limites conservadores). Não alterar a sintaxe previamente definida. O checkpoint funcional mantém c140d6d e CI #6 verde conforme as evidências compartilhadas. Este patch não altera crates, dependências ou Cargo.lock do workspace principal.

## Implementação proposta
Crate isolada `tooling/xlsx-poc` com `inspect(&[u8]) -> Result<Inspection, GuardError>`. A função retorna somente contagens de partes, bytes efetivamente lidos, eventos XML e abas, ou código fixo de erro. Não produz tabela, não extrai, não abre arquivos, não executa fórmulas, não segue relacionamentos e não expõe conteúdo de células em diagnósticos. O módulo é puro em relação ao filesystem e à rede, proíbe unsafe no próprio código e não pode ampliar os limites pela API pública. Isso não prova ausência de unsafe em dependências.

### Framing e descompactação
- Verificar envelope ZIP32 e contagem real de entradas antes de criar ZipArchive; aceitar somente Stored ou Deflate.
- Recusar entradas duplicadas, não previstas, ZIP64, discos múltiplos, extra fields, comentários, data descriptors, crypto, links, modos especiais, registros locais discrepantes, intervalos sobrepostos ou lacunas, prefixos/sufixos não previstos.
- Perfil inicial de compatibilidade propositalmente estreito: arquivos válidos que utilizem essas variantes podem ser recusados. Não declarar compatibilidade geral com Excel; ampliar apenas mediante evidência.
- Usar biblioteca zip para interpretação final, checagem de consistência, leitura e descompressão. A inspeção própria verifica metadados e framing, não reimplementa DEFLATE. Verificar nome/size recebido da biblioteca; ler até EOF, esperar verificação CRC e recusar divergências.
- Contabilizar efetivamente em buffer de 8 KiB, até um byte além da margem restante para detectar excesso, sem alocação baseada em tamanho não verificado. Carregar uma parte por vez. Tamanho declarado não substitui a contagem efetiva.
- Limites: 1 MiB de input, 2 MiB por parte, 8 MiB de expansão total, 128 partes, 32 abas, profundidade XML 64, 1 milhão de eventos XML (EOF não contado). Adicionais de defesa: 64 atributos por tag, nome/atributo limitado, campo bruto de atributo até 64 KiB, ids de relação até 128 bytes. Limites de linhas, colunas, células e texto decodificado pertencem ao decoder F4d.4c, não estão implementados neste patch.

### XML e grafo
- XML UTF-8, perfil de declarações XML 1.0; DTD, entidades desconhecidas, PI, CDATA, codificações não suportadas, múltiplas raízes, texto fora de raiz, atributos duplicados, nesting excessivo são recusados. Entidades XML básicas e referências numéricas válidas são permitidas.
- Lista explícita de partes de workbook, worksheets, styles, sharedStrings, theme e propriedades convencionais. Recusar binários/macros/outros formatos e arquivos de relações não previstos. Não aceitar relações para caminhos de host; somente alvos existentes e tipos esperados; conferir manifest, overrides, links únicos e IDs das abas com o grafo.
- Inspeção também das abas não selecionadas; elementos de fórmula (incluindo fórmulas cacheadas), definedName, conexões/links externos e elementos explicitamente bloqueados são recusados. O guard verifica nomes locais conservadoramente. Nas partes de metadados usa um perfil sem prefixos nos elementos e restringe redefinição de namespace.
- Não é um validador completo de OPC/SpreadsheetML, namespaces, nomes XML ou semântica de células; sucesso do guard não prova que uma planilha é válida. O decoder posterior precisa trabalhar sobre os mesmos bytes sob os mesmos orçamentos, validar namespaces/contexto completo e concluir a checagem de células, coordenadas, dimensões, estilo, strings compartilhadas e tipos antes de produzir tabela. Nenhum resultado poderá liberar efeitos reais a partir deste módulo isolado.

## Dependências candidatas
- zip = 9.10.1, defaults desabilitados, somente deflate-flate2-zlib-rs (evita leitores de formatos/crypto desnecessários; transitivas serão inventariadas pelo lock).
- quick-xml = 0.43.0, defaults desabilitados, API de eventos sobre str. Não usar NsReader sem desenho explícito de limites de namespace.
- Referências verificadas: [zip crate](https://docs.rs/crate/zip/latest), [features e MSRV](https://docs.rs/crate/zip/latest/source/Cargo.toml.orig), [ZipArchive](https://docs.rs/zip/latest/zip/read/struct.ZipArchive.html), [quick-xml](https://docs.rs/crate/quick-xml/latest), [eventos XML](https://docs.rs/quick-xml/latest/quick_xml/events/enum.Event.html).
- Em particular, os advisories [RUSTSEC-2026-0367](https://rustsec.org/advisories/RUSTSEC-2026-0367.html), [0369](https://rustsec.org/advisories/RUSTSEC-2026-0369.html), [0429](https://rustsec.org/advisories/RUSTSEC-2026-0429.html) dizem respeito à extração ZIP e indicam correções a partir de 9.0.0; não chamar APIs de extração. [0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) e [0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html) descrevem custos de atributos/namespaces do quick-xml com correções a partir de 0.41.0. Isso não é um audit do lockfile nem uma garantia de segurança.
- Não foi gerado Cargo.lock nesta máquina sem toolchain Rust. Gerar localmente, conferir dependências, versões/licenças, executar audit dedicado e versionar lockfile isolada somente após validação. Nenhuma dependência promovida ao workspace principal.

## Evidência e validação
31 arquivos pequenos sintéticos gerados com OpenPyXL 3.1.5 e zipfile (Python) e normalizados. Regeneração em duas rodadas gerou SHA-256 idênticos; artefatos positivos têm 10 partes XML e a mesma carga em Stored/Deflate (17.871 bytes descompactados no caso desta geração). Os controles de duplicidade, fórmula na segunda aba, CRC inválido e teto de tamanho dos fixtures foram conferidos em Python. O script de geração é opcional; Cargo usa os bytes incorporados com include_bytes e não precisa de Python ou Excel. Nenhum arquivo real do usuário. Fixtures negativas são pequenas e controladas.

39 testes Rust definidos (6 unitários + 33 integração; conferir contagem efetiva com Cargo), abrangendo framing, grafo, fórmulas, truncamento, CRC, limites unitários de expansão efetiva, UTF-8, XML e casos positivos. **Aprovados posteriormente no Windows** conforme log do autor: 39/39 debug e release offline, fmt e Clippy sem warnings. Cargo audit informou scanning de 37 dependências sem incidente visível; código de saída 0 confirmado posteriormente no gate F4d.4c. Não tomar contagem prevista como aprovação.

### Comandos no Windows (raiz do repositório)

```powershell
cargo generate-lockfile --manifest-path tooling/xlsx-poc/Cargo.toml;
cargo fetch --manifest-path tooling/xlsx-poc/Cargo.toml --locked;
cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
cargo clippy --manifest-path tooling/xlsx-poc/Cargo.toml --all-targets --locked --offline -- -D warnings;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --quiet;
cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --quiet;
cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml -- --check;
cargo audit --file tooling/xlsx-poc/Cargo.lock;
```

A primeira consulta ao registry é intencional, não executar com offline até completar o fetch. Se alguma etapa falhar, não avançar, não mudar os limites nem retirar testes apenas para obter verde. Registrar cargo metadata e versões/licenças transitivas, e a mesma PoC em Linux/CI quando houver checkpoint Git.

## Próximo gate
[F4d.4c — decoder tipado](F4d_4C_DECODER_XLSX.md) entregue após aprovação local dos testes e Clippy; audit exit 0 registrado em F4d.4c; inventário e verificação física ainda necessários antes da promoção. Continuar a investigar limites efetivamente impostos pela biblioteca, inclusive consumo de CPU/memória, integridade física/stream e validação de namespace. Sem generalizar compatibilidade ou liberar leitura de XLSX até completar os gates seguintes. Manter filesystem experimental, sem promoção padrão.
