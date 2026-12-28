# F4d.4d.2 — Sintaxe sheet e simulação XLSX

27/12/2026 | Windows aprovado. Recorte histórico: somente leitura virtual de XLSX.
F4d.4d.1 aprovada pelo autor no Windows: 14/14 regressões do bridge,
104/104 PoC, depth_cli 3/3, check, Clippy padrão/experimental e audit
(exit 0, 75 dependências). Matriz: 921 ativos padrão e 964 experimentais,
debug e release, zero falhas, um ignorado por configuração, exit 0.
O novo patch não altera Cargo.toml nem Cargo.lock.

## Contrato

```abs
read clientes from: "entrada/clientes.xlsx" sheet: "Clientes" columns:
    text id
    text nome
    int idade
    bool ativo

ativos = filter clientes where ativo == true
show ativos
total = len(ativos)
show "Clientes ativos: {total}"
save ativos to: "saida/ativos.json"
```

A aba é nomeada explicitamente por literal text estático, exato e
sensível a maiúsculas/minúsculas. Sem escolha automática. O nome tem
1–31 caracteres e não aceita caracteres de controle ou []:*?/\.
`sheet:` é contextual e requer `columns:`; incompatível com `separator:`.
A extensão é .xlsx, em minúsculas, em todos os possíveis alvos
comprovados no preflight. CSV e JSON preservam seus contratos. `read`
sem columns continua a leitura de texto, sem inferência de formato.
A tabela resultante usa o schema canônico, com filter/show/len e
save CSV/JSON; escrita XLSX continua proibida.

## Simulação binária

A configuração TOML conserva [files] textual e acrescenta [files_hex]:
mapa de caminhos virtuais para bytes hexadecimais contíguos (dois
dígitos por byte, sem espaços). Não referencia arquivos físicos.
O limite de 1 MiB da configuração limita a carga hexadecimal a menos
de 512 KiB no CLI; fixtures fornecidas diretamente por Rust mantêm o
limite binário individual de 1 MiB. As demais cotas de fixture,
leitura, expansão, células, operação e texto permanecem aplicáveis.
Caminhos virtuais repetidos ou inconsistentes são rejeitados.
Um fixture ausente não autoriza fallback ao disco. Realização das
operações continua exclusivamente em memória, com grants explícitos
e registro virtual. O preflight de execução real nega a rota XLSX
inclusive no build experimental, antes de qualquer efeito.

```powershell
cargo run --quiet -p absoluta-cli --locked --offline -- simulate examples/data/xlsx_simulation.abs --with examples/simulations/clientes-xlsx.toml;
```

A fixture contém a planilha sintética writer_1 da etapa anterior:
Clientes (uma linha ativa, ID textual 00001) e Outra (uma coluna).
A validação integra sintaxe, análise, efeito, orçamento e decoder
puro. O decoder examina o workbook inteiro, inclusive abas não
selecionadas, e não executa fórmulas nem acessa links.
O relatório virtual deve mostrar uma linha e duas operações confirmadas.

## Validação Windows aprovada

```powershell
cargo fmt --all;
cargo check --workspace --locked --offline;
cargo test -p absoluta-core --test xlsx_simulation --locked --offline --quiet;
cargo test -p absoluta-core --features experimental-files --test xlsx_simulation --locked --offline --quiet;
cargo test -p absoluta-cli --test xlsx_simulation_cli --locked --offline --quiet;
cargo test -p absoluta-cli --test depth_cli --locked --offline --quiet;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
```

Testes adicionados: 11 Core padrão / 12 experimental; 5 CLI.
Exigem a base cumulativa F4d.4d.1 e fixtures XLSX de etapas anteriores.
Check, testes direcionados, simulação e Clippy aprovados. Correção de chunks_exact para as_chunks validada pelo autor. Matriz executada duas vezes: 938/938 ativos padrão, 981/981 ativos experimentais em debug e release, zero falhas e um ignorado por configuração, exit 0. CI ainda a confirmar.

Próximo gate: [F4d.4e](F4d_4E_EXECUCAO_XLSX.md), leitura experimental real por adaptador
autorizado; depois F4d.4f inspeção documental e F4d.5 homologação RF11.
