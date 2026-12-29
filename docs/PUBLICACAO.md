# Preparação da publicação — 0.1.0 pré-alpha

A F5 foi encerrada em `637cbe43a91e7546ffc1b25070597d3f9996448a`, CI #55 verde. O autor aprovou a licença MIT OR Apache-2.0 e a preservação do e-mail de autoria registrado no histórico. Esta etapa não altera sintaxe, mecanismos de autorização, engine, versões fixadas nem lockfiles. Não é F6, publicação pública, release assinada ou autorização para crates.io.

## Gates de publicação

- [x] F5 encerrada, CI #55 verde.
- [x] Licença de código e documentação próprios escolhida pelo autor (MIT OR Apache-2.0), arquivos e metadados adicionados.
- [x] README de entrada, manual HTML, contribuição e política de segurança atualizados.
- [x] CI cumulativa do PR #13 verde (CI #56: Windows/Linux, auditoria e perfis; macOS opcional ignorado). Preview #1: quatro jobs aprovados; integrado à main em `b6bfbbb`.
- [x] Benchmark comparativo atual conferido: [parecer](PUBLICACAO_RESULTADOS.md) e [JSON integral](PUBLICACAO_BENCHMARK_WINDOWS.json). Calamine segue mais rápida nesse recorte hospedado; não misturar resultados de máquinas diferentes.
- [ ] Revisar inventário de licenças/avisos de dependências, de código reaproveitado, assets e dados. Os ZIPs candidatos preservam arquivos de atribuição encontrados e a declaração de todos os crates de metadata, inclusive build/dev/transitivos; inventário não prova compatibilidade nem completude.
- [ ] Executar varredura do histórico com checkout completo, avaliar todos os candidatos e limitações. Complementar com scanner de segredos adequado e revisão manual de branches, tags, commits (incluindo autor/e-mail), fixtures, ZIPs de baseline, docs de histórico, arquivos não rastreados, issues/PRs, logs e artifacts do Actions. Não tratar ausência de alertas como garantia; rotacionar credenciais expostas e bloquear abertura até solução de eventual histórico sensível.
- [ ] Ativar e verificar Report a vulnerability do GitHub imediatamente após a autorização de abrir o repo; o mantenedor escolheu somente esse canal, sem designar e-mail. Ver [revisão técnica](PUBLICACAO_REVISAO.md). Nunca solicitar detalhes exploráveis publicamente.
- [ ] Validar instaladores Windows (padrão e experimental), instalação por usuário, PATH, atualização, desinstalação e preservação dos arquivos próprios. Validar TAR.GZ Linux e ZIPs extraídos em ambientes limpos; conferir SHA-256 e origem do commit. Não promover binários não assinados como distribuição estável; explicar requisitos de runtime/plataforma. Não incluir API keys, dados reais, modelos de IA ou configuração pessoal.
- [ ] Autor revisar manual, README, licença, benchmark, dados/identidade e pacotes. Autorizar explicitamente a mudança de visibilidade. Decisão final de publicação permanece manual.

## Benchmark em máquina do autor

Reproduzir o harness anterior antes de comparar números históricos do PC do autor. Em PowerShell, após atualizar a main e garantir workspace limpo, criar venv **fora** do Git e não modificar dependências da linguagem:

```powershell
cd F:\Projects\absoluta
git switch main
git pull --ff-only origin main
cargo fetch --locked
cargo build -p absoluta-cli --features experimental-files --release --locked --offline
$benchEnv = Join-Path $env:TEMP ("absoluta-preview-" + [guid]::NewGuid().ToString("N"))
python -m venv $benchEnv
$benchPython = Join-Path $benchEnv "Scripts\python.exe"
& $benchPython -m pip install "pandas==3.1.2" "openpyxl==3.1.5" "python-calamine==0.11.0" "psutil==7.2.2"
$result = Join-Path "$HOME\Downloads" ("absoluta-preview-" + [guid]::NewGuid().ToString("N") + ".json")
& $benchPython -B tooling/benchmarks/data_benchmark.py --absoluta ".\target\release\absoluta.exe" --require-all --memory --output $result
$LASTEXITCODE
$result
```

Se algum passo falhar, não avance nem publique resultados parciais como conclusivos. Logs e resultados brutos ficam fora do Git até revisão de metadados e dados. A CI de preview usa o harness existente, sem chamadas de IA/pagas. A medição hospedada não substitui a medição do PC do autor.

## Verificação de histórico e privacidade

`python -B scripts/ci/review_history.py caminho-novo.json` em clone Git completo. O programa emite hashes de objetos e classes de achado, nunca os valores capturados. É triagem auxiliar com expressões regulares, inclui ZIP/XLSX limitados sem extrair; fixtures propositalmente malformadas podem causar limitações. Na triagem do PR #13, 78 commits e 852 blobs foram examinados, sem candidatos a segredo pelos padrões utilizados. O caminho sintético de um teste e quatro fixtures XLSX intencionalmente malformadas foram avaliados. Isso não conclui a revisão integral de conteúdo hospedado. Um candidato a segredo falha o job até decisão/revisão; resultados de privacidade e limitações exigem revisão humana. A busca cobre refs locais e HEAD, não todo conteúdo hospedado nem dados apagados da máquina. Preserve o relatório em privado.

## Distribuição

O workflow **Absoluta preview candidate** produz candidatos ZIP Windows e Linux x86_64 padrão/experimental, com hashes, código de origem do build, documentação HTML, exemplos e avisos de terceiros encontrados. Retenção curta dos artifacts. Esses artifacts não são GitHub Releases. Não habilita deploy, publishing ou atualização automática de visibilidade. A build padrão não permite execução real de arquivos/IA. Cargo publish está desabilitado nas crates próprias.

Para hospedar o guia, o mantenedor pode servir `docs/ABSOLUTA_MANUAL.html` como HTML estático (ou copiá-lo para index.html). Os links de contratos apontam para o GitHub; enquanto o repo for privado exigem acesso. Não há chamada de IA na página.

O workflow adicional **Absoluta distribution candidate** prepara instaladores Inno Setup Windows, ZIPs portáteis, TAR.GZ Linux, hashes e smoke tests de instalação. Veja [INSTALL.md](INSTALL.md). O workflow manual **Absoluta private release draft** exige CI e distribuição verdes no mesmo commit da main e confirmação explícita da revisão; prepara uma pré-release em rascunho, não publica nem altera a visibilidade. Os builds Windows usam CRT estático; Windows 10 ainda exige teste local. A publicação continua condicionada às evidências e à revisão.

## Retomada

Após concluir e registrar o gate de publicação, seguir F6 em [ROADMAP_BACKEND.md](ROADMAP_BACKEND.md). Nenhuma sintaxe F6 está aprovada nesta entrega. Primeiro ADR sobre arquitetura e necessidades; autor homologa sintaxe antes de implementar.
