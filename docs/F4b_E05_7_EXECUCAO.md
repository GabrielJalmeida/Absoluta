# E05.7 — Execução controlada de arquivos experimental

26/12/2026. Validada no recorte Windows/Linux comprovado. Gate E05 pendente; não distribuir
como versão pronta ou sandbox. E05.6 validada no recorte local
observado (ver F4b_E05_6_BOOTSTRAP.md). Sem nova dependência, versão,
lockfile ou sintaxe da linguagem.

## Rota experimental

O binário padrão mantém deny de arquivos e de todas as flags reais.
Em uma build explícita não padrão, com experimental-files e Windows/Unix,
o operador pode experimentar a forma já escolhida para o MVP:

```powershell
absoluta files init projeto/programa.abs
absoluta projeto/programa.abs -r entrada -w saida
absoluta files status projeto/programa.abs
```

Init é operação separada e exclusiva. Exige âncora local confiável,
fonte .abs numa subpasta dedicada, store run-journal irmão da árvore
de fonte; sem criação automática, sem redescoberta ou fallback. A
fonte tem seleção relativa UTF-8; raiz de grants é seu diretório pai,
não cwd. -r/--read e -w/--write são independentes; DIR deve ser nome
relativo validado, sem glob, traversal, raiz implícita ou alias
proibido. Até 64 ocorrências por invocação (duplicatas idênticas
idempotentes no modelo). Neste recorte os diretórios precisam existir;
write permite criar arquivo novo, nunca overwrite, delete ou mkdir.
Limites e identidade de diretórios/objetos verificados pelo adapter.
O namespace interno .absoluta-poc-stage-* é reservado no parser lexical
de caminhos, inclusive para leitura, alvos de simulação e grants.
Não é keyword da linguagem nem um prefixo genérico de arquivo de usuário.

Somente flags de arquivo explícitas selecionam a rota experimental,
tanto em run FILE.abs quanto FILE.abs. Sem elas, o interpreter comum
continua negando efeitos de arquivos, mesmo após init e mesmo que
haja policy em nome convencional. Check, simulate e --dry-run nunca
selecionam o adapter; recusam as flags reais em qualquer ordem.
--with continua exclusivo de simulate. Ajuda da build experimental
anuncia a rota; build padrão não a anuncia nem a aceita.

## Policy restritiva (separada dos grants)

TOML explícito escolhido pelo operador com -p/--policy.
Apenas a rota experimental aceita a extensão abaixo:

```toml
policy_version = 1
[console]
read = false
write = true
[fs]
read_roots = ["entrada"]
write_roots = ["saida"]
[limits]
max_steps = 100000
```

Seleção opcional e confiável; sem busca de policy automática.
Sem policy, grants explícitos e console compatível, sob tetos do
runtime/adapter. Com policy, a interseção de raízes para cada
operação é o teto; campos/section omitidos negam seus efeitos.
Policy sozinha nunca concede arquivos; CLI comum continua
rejeitando [fs]. Arrays de texto relativos, até 64 entradas totais;
unknown, duplicate, tipo errado, path inválido e overwrite mesmo
declarado false não são aceitos nessa candidata. Os limites vigentes
de policy e as regras de seleção do arquivo de configuração
confiável são preservados. Nenhum conteúdo de policy vira autoridade
ambiental nem é emitido em diagnóstico de parsing.

## Preflight e diagnóstico

SourceRoot usa handle aberto na âncora, preservando snapshot e
identidade observada. Código e diagnóstico de posição usam os mesmos
bytes (FileId local); não há reabertura ambiente para interpretar.
O Core analisa todos os pontos potenciais, incluindo ramos não
executados, fixa proveniência limitada de caminhos literais ou slot
cujas atribuições são literais. Ask/read/computação de caminho não
conferem autoridade. Preflight puro agora antecede pinagem de roots
e reserva de journal; negação ou erro de análise não consome run.
O interpreter recompõe o plano na execução e verifica alvos em runtime.
A verificação física do caminho não é um resultado da análise estática.

Interface experimental usa stdout para show e stderr para erros.
--format json usa o envelope v1 de diagnóstico de run, com a seleção
relativa do operador, span/linha/coluna da fonte onde disponíveis.
Erros de uso/seletor podem manter formato humano, como CLI comum.
Mensagens do adapter são fixas, sem payload, caminhos reais de
dados ou detalhes arbitrários do SO. Diagnósticos de sintaxe/tipos
podem referir-se ao próprio código do usuário. Show preserva texto
explicitamente mostrado; não é sanitização de stdout.

## Journal e efeito observado

Execução usa o adapter já exercitado por fixtures, com identidade
de fonte/raiz/store e no-clobber. Reabre anexos e verifica objetos
durante operações; não reexecuta automaticamente. Se a verificação
falhar depois da reserva do run, trata como desconhecida, preserva
o journal não selado. Falha conhecida sela run stopped quando
possível; erro pós publicação ou falha de registro final não implica
que efeitos tenham sido desfeitos. Um erro de runtime posterior
pode conservar efeitos anteriores, inclusive stdout e arquivos
novos. Não transação multi-arquivo nem exactly-once.
Contrato histórico E05.7 (anterior à candidata E05.8):
Histórico incerto/interrompido, inválido ou cheio impede admissão
de um novo run; 16 runs por store, nenhuma rotação, limpeza
automática, restauração ou retry. Não apagar journal para contornar
bloqueio. O autor aprovou arquivamento explícito limitado em E05.8; ver F4b_E05_8_ARQUIVO.md. Retenção ilimitada não foi aprovada.

## Teste manual proposto (somente dados fictícios)

Após validar o build experimental, a partir da raiz do repositório:

```powershell
$abs = (Resolve-Path ".\target\release\absoluta.exe").Path
$demo = Join-Path $env:TEMP ("absoluta-e05-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path "$demo\projeto\entrada", "$demo\projeto\saida" -Force | Out-Null
Set-Content -Path "$demo\projeto\entrada\dados.txt" -Value "Dados ficticios" -Encoding utf8
@'
read dados from: "entrada/dados.txt"
save dados to: "saida/resultado.txt"
show dados
'@ | Set-Content -Path "$demo\projeto\programa.abs" -Encoding utf8
Push-Location $demo
try {
    & $abs files init projeto/programa.abs
    if ($LASTEXITCODE -ne 0) { throw "Init falhou" }
    & $abs projeto/programa.abs -r entrada -w saida
    if ($LASTEXITCODE -ne 0) { throw "Run falhou" }
    Get-Content projeto/saida/resultado.txt
    & $abs files status projeto/programa.abs
} finally {
    Pop-Location
}
```

Usar o binário experimental recém construído, não o executável
global. Manter diretório de teste para inspeção. Não rodar a
demonstração em dados reais nem criar store no repositório.

## Testes e gates

Recorte Windows x86_64 MSVC, logs de 26/12/2026 compartilhados pelo autor:

| Verificação | Evidência |
|---|---|
| Suite release padrão offline | 751 aprovados, 0 falhas, 1 ignorado |
| Suite release com experimental-files offline | 770 aprovados, 0 falhas, 1 ignorado |
| Alvo adapter_api com feature | 20/20, duas execuções aprovadas |
| Teste separado de symlink release | 1/1, duas execuções aprovadas |
| Check e Clippy com feature, build release ambos modos | Aprovados |
| Execução manual sintética | Três ambientes temporários independentes: read confirmado, write.new confirmado com evidência de metadados, 1/16 runs sealed-completed; conteúdo exibido e relido pelo operador |

O teste manual realizado não demonstra segurança contra adversário de SO,
durabilidade após perda de energia, verificação criptográfica dos bytes
ou capacidade de processar fontes/dados reais sem supervisão.

E05.7: revisão d667788, Windows x86_64 MSVC (NTFS nas unidades do repositório e temporário) e Kali Linux x86_64 GNU (ext4, temporário de testes em ext4; /tmp do sistema em tmpfs); suites debug/release offline e builds padrão/experimental, fmt/check/Clippy aprovados. Windows: 751 ativos padrão e 770 com feature, um symlink ignorado e aprovado separadamente duas vezes; Linux: 751/770 ativos, nenhum ignorado. Três demonstrações Windows e uma Linux completas; cmp confirmou igualdade dos bytes no Linux. Resultados são locais, não auditoria independente.
Sem prova de ausência de bugs. Não houve compilação no ambiente de elaboração; os resultados são logs locais do autor.

Próximo gate: seguir [F4b_E05_HOMOLOGACAO.md](F4b_E05_HOMOLOGACAO.md):
validação da candidata E05.8 nos dois sistemas, riscos residuais e retenção limitada.
Sem distribuição ou promoção à build padrão até homologação e decisão
do autor. Em caso de dúvida, manter bloqueio.
