# F6g.4 — operação e pacote local experimental

02/01/2027. Homologada no #106 (ver aceite ao final), após #105, main `e8719e06dcd48716f41fcacd8c4e0152dd8896b0`, árvore `775d94f8e8ac29cea9de6e5a8ffaef6a983bee65`. Sem alteração de runtime, sintaxe, identidade, executor, limites, dependência ou contrato HTTP. O exemplo preexistente `domain_http` é legado, **não autenticado**, apenas IPv4 loopback e catálogo fictício volátil; não é o listener protegido F6f nem o caminho PG. Não usar dados reais, proxy reverso, tunelamento, bind externo ou deploy. Nenhuma release pública, instalador, serviço automático ou inclusão no pacote normal da linguagem.

## Operador local — sem instalar a linguagem

O CI de distribuição prepara ZIP separado por plataforma (Windows x86_64 e Linux x86_64), apenas para revisão experimental. A evidência da pipeline inclui a soma SHA-256 do ZIP, `BUILD.json` com commit, plataforma, modo, hashes de todos os membros, avisos de dependências e do toolchain, licenças e este roteiro. Inventário conservador baseado no metadata --all-features, não lista exata de links nem aceite jurídico; verificar avisos antes de redistribuir. Hashes detectam corrupção, não autenticam autoria; conferir com evidência de CI confiável.

1. Obter o candidato da execução de CI aceita e o arquivo .zip.sha256 correspondente. Conferir a soma antes de extrair: Windows `Get-FileHash -Algorithm SHA256 .\absoluta-loopback-fixture-windows-x86_64.zip`; Linux `sha256sum absoluta-loopback-fixture-linux-x86_64.zip`. Comparar com o hash no arquivo lateral e na execução aprovada. Extrair em diretório novo e verificar BUILD.json e hash do executável.
2. Abrir um terminal numa pasta de trabalho vazia. Executar o binário extraído por caminho explícito: Windows `& "C:\candidato\domain_http.exe"`; Linux `chmod +x /candidato/domain_http` e `/candidato/domain_http`. Substituir o caminho pelo real. Não há opções de bind, fonte enviada por cliente, configuração de banco ou segredo.
3. Aguardar o banner `Experimental Absoluta domain backend: http://127.0.0.1:PORTA`. O processo deve permanecer no terminal; não reutilizar porta de uma execução anterior. Testar somente o endereço recém-informado; GET /health deve retornar 200 e {"status":"ok"}. Se falhar, parar o processo e inspecionar erro; não repetir mutações automaticamente.
4. Em outro PowerShell, usar a porta apresentada (exemplo **ilustrativo**, não fixa):
```powershell
$base = "http://127.0.0.1:49152"
Invoke-RestMethod -Method Get -Uri "$base/health"
Invoke-RestMethod -Method Post -Uri "$base/produtos/listar" -ContentType "application/json" -Body "[]"
Invoke-RestMethod -Method Post -Uri "$base/produtos/criar" -ContentType "application/json" -Body '[{"id":1,"nome":"caderno ficticio","quantidade":4}]'
Invoke-RestMethod -Method Post -Uri "$base/produtos/listar" -ContentType "application/json" -Body "[]"
```
No Linux, usar curl com endereço da execução, -H 'Content-Type: application/json' e -d com os mesmos argumentos JSON. O resultado de domínio fail com HTTP 200 é distinto de erro de transporte; 400 rejeita entrada, 503 busy não autoriza replay automático. 
5. Enter no terminal do servidor fecha entrada de operação via supervisor. Aguardar retorno ao terminal; EOF de stdin também encerra. Se o processo não encerrar, não tratá-lo como shutdown normal: identificar e encerrar somente o processo local iniciado; registrar falha. Após sair, a conexão ao endereço antigo deve ser recusada. Reiniciar pelo mesmo binário novamente e verificar health e lista vazia. Isso **não** demonstra recuperação durável PG. Não há estado que precise migrar ou restaurar no fixture de memória.

## Gate executável, separado da release padrão

`scripts/ci/backend_local_package.py`: gera o ZIP a partir do exemplo release existente, copia avisos pelo coletor já usado pela distribuição, gera manifest com hash de cada membro e checksum externo. Verifica checksum, CRC, nomes inequívocos/sem travessia ou symlink, membership, commit/plataforma e hashes; extrai em pasta nova, não sobrescreve instalação. O smoke executa unicamente o binário extraído em cwd vazio, sem source tree e sem configuração fornecida ao processo. Não executa arquivos de um ZIP arbitrário recebido de fora. O pacote não é uma sandbox.

Dois processos reais sequenciais, sem replay: (1) banner loopback, health, catálogo vazio, criar e rejeitar duplicado, rejeitar model incompleto, atualizar e conferir catálogo, Enter, exit 0 e recusa TCP; (2) banner novo, health, catálogo vazio, EOF, exit 0 e recusa TCP. Timeout por passo/probe; kill apenas como limpeza de falha (não sucesso). Sem arquivo no cwd. Startup até banner, shutdown até exit e probe pós-exit em ns separados; não confundir probe Windows com supervisor. São 9 verificações HTTP por plataforma e 2 ciclos de processo, não benchmark ou SLO.

O CI executa oito testes Python de integridade, caminhos (inclusive nome original antes de normalização de separadores/NUL pelo leitor ZIP), alias, proveniência, membro alterado e readiness exata e executa o pacote em Windows/Linux nos jobs de distribuição preexistentes. Artefato separado `backend-local-operator-{platform}`: ZIP, .zip.sha256, report.json; marcador `F6G_LOCAL_PACKAGE` com digest, commit e observações. Gatilho PG inclui o harness para preservar 21/21 exigidos. Exigir todos os 21 jobs obrigatórios, preview adicional, revisar os dois marcadores e ZIPs, logs, checksums, provenance tree e resultados antes do merge. Sem nova decisão de produção; F6g.5 review final depois de aceitar esta fase.

## Reproduzir via checkout confiável (sem publicação)

Após cargo fetch --locked:
```text
cargo build -p absoluta-server --features local-http --example domain_http --release --locked --offline
cargo metadata --locked --offline --all-features --format-version 1
```
Salvar metadata em JSON UTF-8 e executar `python scripts/ci/backend_local_package.py --binary target/release/examples/domain_http.exe --metadata metadata.json --platform windows-x86_64 --output candidate-local` (Linux omitir .exe e usar linux-x86_64). O diretório de saída não deve existir. O CI Windows usa CRT estático já empregado na distribuição; não inferir compatibilidade com Windows 10 sem teste nessa versão. O candidato Linux é validado no runner Ubuntu, não garante outras distribuições.

## Aceite confirmado em 02/01/2027

PR #106 integrado na main `fac8527e9af4e942f6f0c9872852a4d7cc29fcd6`, head `d3ee678b592298efafcb2f36a42096acdd20567e`, checkout CI `dd670bada8f6fcbb4c546c0d8f9d8a8e716c9a0a`, árvore idêntica `29b7a2ca45cfc921f1bcb8dc038b8a2718b25d0f`. [CI 15/15](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53252169550), [PG 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53252169586), [distribuição 3/3](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53252169561), [preview 4/4](https://github.com/GabrielJalmeida/Absoluta/actions/runs/53252169557); macOS opcional skipped. Normalização de nome ZIP Windows detectada e corrigida antes de aceite (nome original + NUL; teste injeta nome bruto). Dois ZIPs baixados e verificados (SHA256 API, CRC interno/externo, relatório igual ao marcador, checksums, 414 membros cada, 131 declarações de dependências e 15 avisos do toolchain cada). Artefatos 18447525785 Linux e 18446378587 Windows. Ambos os processos por host deram exit 0 e recusa posterior; 9 operações HTTP por host. Medições de processo em ms, sem SLO:

| Plataforma | Startup Enter/EOF | Stop Enter/EOF | Probe posterior Enter/EOF |
|---|---:|---:|---:|
| Linux | 1,843 / 1,358 | 0,529 / 0,407 | 0,056 / 0,049 |
| Windows | 14,641 / 9,187 | 3,111 / 2,824 | 2.005,601 / 2.021,674 |

Próximo: [F6g.5](F6G_5_FINAL_GATE_REVIEW.md), revisão agregada e regressão de dois processos simultâneos e separação da distribuição CLI. Não confundir com release pública ou prova de produção.
