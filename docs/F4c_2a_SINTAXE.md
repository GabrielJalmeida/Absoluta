# F4c.2a — Codec no Core e superfície sintática de tabelas

27/12/2026. Validada no Windows; documento histórico. Não é release nem execução S3.

## Evidência de entrada

F4c.1 aprovada nos logs Windows: 17/17 testes de conformidade em debug e release offline, Clippy estrito, fmt e fmt --check. Cargo.lock isolada gerada. Isso valida o protótipo, não a integração. CI Windows/Linux #1 verde no commit E05.8 anterior.

## Superfície aprovada

```absoluta
read clientes from: "entrada/clientes.csv" columns:
    text id
    int idade
    bool ativo

ativos = filter clientes where ativo == true
show ativos
save ativos to: "saida/ativos.csv"
```

Separador padrão vírgula. Para ponto e vírgula, acrescentar
`separator: ";"` antes de `columns:`. Sem autodetecção; `read` sem
columns conserva a leitura Text, até quando o arquivo termina em .csv.
Quatro espaços por nível, uma coluna por linha, até 128 colunas.
Palavras columns, separator, filter e where são contextuais, não novas
keywords globais. Caminho mantém a gramática de expressão existente.
Neste recorte, o separador deve ser literal Text de um separador
admitido; o filtro planejado é coluna == literal escalar de tipo igual.
Não introduz variável de linha livre, coerção, chamadas dentro do where ou
expressões arbitrárias no plano de filtro inicial.

## Mudanças

- `absoluta-core::table`: codec puro validado na PoC, sem acesso ao host
  ou filesystem. Limites por operação, schema ordenado, células tipadas,
  proveniência e writer no-clobber no sentido de retornar bytes apenas
  após sucesso (não é gravação de arquivo). O no-clobber do arquivo real
  continuará responsabilidade do adapter.
- Dependência candidata csv = "=1.4.0"; os 17 testes de conformidade da
  PoC migram sem mudanças semânticas. O caminho histórico tooling/csv-poc
  reexporta o Core e preserva um smoke, evitando duas implementações.
- AST/parser/lowering representam ReadTable/TableRead, ColumnDecl e
  Filter, spans, limites e escopo sintático. Sem alteração no lexer.
- Helpers estáticos de schema/separador e igualdade reusam regras
  escalares existentes. O resolver verifica schema/separador e resolve o
  caminho, mas recusa produzir programa resolvido se houver TableRead
  ou Filter alcançado durante análise. O helper de igualdade é testado
  isoladamente; não é um checker completo de tabelas.
- `ast` e `lowered` inspecionam a superfície. `check`, `run` e
  `simulate` ainda não aceitam um programa de tabela válido: ABS-SEM-001,
  exit 2; erros de sintaxe/schema anteriores podem ter seus próprios
  códigos. Nenhum efeito do script, journal ou autorização é iniciado,
  inclusive se a tabela estiver em função não chamada ou ramo não tomado.
- 13 testes de superfície no Core e 2 testes CLI preparados, além dos
  17 de conformidade migrados. Os números são expectativas, não provas
  de execução.

## Validação e lockfiles

Aplicar na raiz de trabalho após F4c.1. Arquivos completos, sem patch.
Nenhuma lockfile é sobrescrita pelo ZIP. Atualizar a dependência e a
topologia do workspace isolado com Cargo usando o cache já obtido:

```powershell
cargo check --workspace --offline;
cargo check --manifest-path tooling/csv-poc/Cargo.toml --offline;
git diff -- Cargo.lock;
cargo fmt --all;
cargo fmt --manifest-path tooling/csv-poc/Cargo.toml;
cargo fmt --all -- --check;
cargo clippy --workspace --all-targets --locked --offline -- -D warnings;
cargo clippy --workspace --features absoluta-cli/experimental-files --all-targets --locked --offline -- -D warnings;
cargo test --workspace --locked --offline --quiet;
cargo test --workspace --release --locked --offline --quiet;
cargo test --workspace --features absoluta-cli/experimental-files --release --locked --offline --quiet;
cargo test --manifest-path tooling/csv-poc/Cargo.toml --locked --offline;
```

Revisar as duas lockfiles (a isolada é nova no working tree). Espera-se
que a raiz acrescente csv, csv-core e ryu e reaproveite as dependências
compatíveis existentes; não fazer update amplo. Se Cargo falhar offline,
compartilhar o erro e o diff; não regenerar indiscriminadamente nem
omitir --locked nos gates posteriores. Revisão de licenças e dependências
transitivas ainda pendente antes da habilitação da execução e publicação.

Inspeção opcional:

```powershell
cargo run --quiet -p absoluta-cli --locked --offline -- ast examples/data/f4c_preview.abs;
cargo run --quiet -p absoluta-cli --locked --offline -- lowered examples/data/f4c_preview.abs;
cargo run --quiet -p absoluta-cli --locked --offline -- check examples/data/f4c_preview.abs;
```

As duas primeiras mostram árvores; a última deve rejeitar com ABS-SEM-001.
Não instalar/reinstalar o binário para esta etapa. Não commitar antes dos
gates locais e revisão do diff.

## Etapas dependentes

F4c.2b: representação estrutural de schema e identidade/tipos de slots
de tabela; conectar o filtro ao checker real, preservar inferência
escalar, definir fronteiras de funções e bindings. Depois: integrar
orçamento cumulativo de materialização/cópias/traversal, leitura real
e simulada nos efeitos existentes, show/len e save com política e
no-clobber. Exercitar deny/allow/simulate em dados fictícios, CI
Windows/Linux e comparação semântica/desempenho equivalente. Não
afrouxar automaticamente o gate de arquivos experimentais.

O ambiente de preparação não disponibiliza Rust/Cargo: foram
feitas inspeção estática e montagem do pacote; compilação, Clippy,
fmt e testes desta integração aguardam os logs locais e CI.

## Evidência posterior

27/12/2026: a primeira execução das suítes falhou somente no teste CLI
que exigia stdout vazio em simulate (o relatório humano de falha é
esperado). Correção testada: alvo table_preview 2/2; Clippy padrão
aprovado; workspace 789 ativos debug e release padrão offline e
815 ativos release experimental offline, 1 ignorado em cada, zero
falhas; Clippy experimental e fmt --check aprovados antes da correção
do teste, fmt após a correção. Smoke histórico 1/1 aprovado.
Lockfile raiz adicionou csv 1.4.0, csv-core 0.1.13 e ryu 1.0.23,
sem mudanças de versões existentes. Linux/CI da F4c ainda pendente.
A etapa seguinte candidata está em [F4c_2b_TIPOS.md](F4c_2b_TIPOS.md).
