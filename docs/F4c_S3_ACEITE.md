# S3 — Aceite manual do primeiro workflow de dados

27/12/2026 | F4c.5 benchmark, aceite manual S3 e CI #5 aprovados. Usar o binário release experimental do benchmark,
dados fictícios e diretório temporário exclusivo. Não usar o executável
instalado antigo. Não promover a feature à build padrão.

## Demonstração real

Da raiz do projeto no PowerShell:

```powershell
$abs = (Resolve-Path ".\target\release\absoluta.exe").Path;
$demo = Join-Path $env:TEMP ("absoluta-s3-" + [guid]::NewGuid().ToString("N"));
New-Item -ItemType Directory -Path "$demo\projeto\entrada", "$demo\projeto\saida" -Force | Out-Null;
Set-Content -Path "$demo\projeto\entrada\clientes.csv" -Encoding ascii -Value @("id,nome,idade,ativo","0001,Ana,22,true","0002,Bruno,31,false","0003,Caio,26,true");
Copy-Item -LiteralPath "examples/data/csv_simulation.abs" -Destination "$demo\projeto\programa.abs";
Push-Location $demo;
try {
    & $abs files init projeto/programa.abs;
    if ($LASTEXITCODE -ne 0) { throw "Init falhou" }
    & $abs projeto/programa.abs -r entrada;
    if ($LASTEXITCODE -ne 4 -or (Test-Path "projeto/saida/ativos.csv")) { throw "Grant denial falhou" }
    & $abs projeto/programa.abs -r entrada -w saida;
    if ($LASTEXITCODE -ne 0) { throw "Execucao falhou" }
    Get-Content projeto/saida/ativos.csv;
    $hash = (Get-FileHash projeto/saida/ativos.csv -Algorithm SHA256).Hash;
    & $abs projeto/programa.abs -r entrada -w saida;
    if ($LASTEXITCODE -ne 3) { throw "No-clobber falhou" }
    if ((Get-FileHash projeto/saida/ativos.csv -Algorithm SHA256).Hash -ne $hash) { throw "Saida alterada" }
    & $abs files status projeto/programa.abs;
    if ($LASTEXITCODE -ne 0) { throw "Status falhou" }
}
finally {
    Pop-Location;
}
```

Resultado esperado:

- primeira execução: ABS-CAP-001, sem autorização de escrita, sem saída;
- segunda: duas linhas ativas (Ana e Caio), IDs com zeros preservados;
- terceira: ABS-RUN-008, arquivo existente não sobrescrito (SHA-256 igual).
  O exemplo pode exibir a tabela antes de alcançar save, pois é a
  ordem dos comandos; não interpretar isso como garantia transacional.
- journal: uma execução selada completed e uma stopped, sem reserva
  para a recusa por autorização. Diretório temporário deixado para inspeção.

Simulação já aprovada no Windows na F4c.3b; pode ser repetida sem
efeitos reais a partir da raiz do repositório:

```powershell
& $abs simulate examples/data/csv_simulation.abs --with examples/simulations/clientes.toml;
```

O operador deve verificar se entende columns, filter/where, grants
-r/-w, save sem sobrescrita e o diário. Confirmar os resultados e
apontar eventuais problemas de legibilidade. Nenhuma nova sintaxe
faz parte do aceite. O check normal de tabela permanece limitado
conforme F4c.4. Depois do aceite, commit/push e CI verde do checkpoint,
iniciar E06/F4d com estudo de formatos e aprovação das decisões.


## Evidência de execução registrada (27/12/2026)

- Autor executou a demonstração em diretório temporário: falta de
  grant de escrita recusada (ABS-CAP-001, exit 4); saída inexistente.
- Execução autorizada exibiu duas linhas (0001 Ana e 0003 Caio),
  preservou IDs e gerou CSV correspondente.
- Nova execução recusou sobrescrita (ABS-RUN-008, exit 3); comparação
  SHA-256 pelo script passou sem exceção.
- Status: Run #1 sealed-completed; Run #2 sealed-stopped, escrita
  failed-known; recusa inicial não reservou execução.
- Commit/push 3ffbf24, working tree limpo, CI #5 verde (5m21s),
  conforme log/captura do autor. S3 aceito no recorte experimental;
  não é homologação universal nem promoção de feature.
- Autor aprovou a direção de [F4d](F4d_DECISOES.md).
