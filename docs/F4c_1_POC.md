# F4c.1 — CSV e tabela tipada (PoC independente)

27/12/2026 | decisão F4c_DECISOES.md aprovada | validada no Windows em debug e release offline (17/17 em cada). Documento histórico da PoC independente.

## O que existe nesta entrega

Crate isolado `tooling/csv-poc`, com seu próprio workspace e futura lockfile.
Não altera Cargo.toml, Cargo.lock, feature experimental-files, código Rust
do runtime, workflow CI ou sintaxe executável. Reusa ScalarType e FiniteFloat
do Core por path. Sem filesystem, host, console ou rede nas funções do
protótipo. A dependência candidata `csv = "=1.4.0"` é usada para decodificação
e serialização, não se reimplementa writer. Versão direta fixada no manifesto;
dependências transitivas serão fixadas na lockfile isolada depois de fetch
e teste. Licença declarada MIT OR Unlicense; revisar transitivas/auditoria
antes de promover ao Core.

Fonte consultada: https://crates.io/crates/csv (1.4.0), 
https://docs.rs/csv/1.4.0/csv/struct.Reader.html,
https://docs.rs/csv/1.4.0/csv/struct.Writer.html.

Fluxo:
1. Validate Schema (nomes ASCII tipo identificador, distintivos, ordenados).
2. Validate bytes UTF-8, BOM único, tamanho, gramática estrita e orçamentos;
   scanner sem materializar strings/células, guarda record/linha/offset.
   A biblioteca csv é permissiva; validação anterior rejeita aspas e
   larguras inválidas, inclusive no último registro.
3. Ler registros via biblioteca csv e exigir concordância de contagem/largura.
   Comparar o header exatamente; converter valores escalares ao tipo
   declarado, sem trim de campos numéricos, sem locale, sem expoentes,
   sem null, sem inferência. Float deve ser finito e usa semântica
   binária (arredondamento/underflow iguais à conversão do f64; não moeda).
4. Materializar colunas tipadas, Table imutável externamente. Filtro
   igualdade encontra coluna por nome, exige tipo exato, preserva origem
   e ordem; cópia limitada (sem compartilhamento neste candidato).
5. Writer csv sobre buffer limitado (1 MiB), sem retornar bytes parciais.
   Recusar fórmulas suspeitas em Text, não-prefixar/apostrofar conteúdo,
   permitir inteiros/float negativos tipados, preservar quotes/newlines.
   Header seguro por regra de identificador. Formula guard conservador:
   não é garantia para qualquer consumidor externo ou delimitador ambíguo.
   A entrada Text pode conter Unicode e tab/CRLF/LF, mas controles
   perigosos e formatação bidirecional explicitamente listada são rejeitados.
   Log/erro não inclui valores de células. show precisa de renderer
   seguro e limitado em etapa futura.

## Limites desta PoC

| Item | Teto |
|---|---:|
| Bytes de entrada e saída | 1 MiB cada, independentes |
| Dados (exclui cabeçalho) | 10.000 registros |
| Colunas | 128 |
| Comprimento de campo decodificado UTF-8 | 64 KiB |
| Células totais (exclui header) | 131.072 |
| Nome de coluna | 128 bytes |

O teto de células limita a amplificação por campos vazios. Capacidades
de vetores dimensionadas pelo scanner; custos relativos mantêm-se
limitados a esta operação, mas o teto não é medição de RSS real, nem
orçamento cumulativo de múltiplas tabelas/execuções. A fase de integração
ainda deve contabilizar materialização, cópias, temporários e instruções
no RuntimeLimits antes de expor novas operações, sem ampliar orçamentos E05.
Não é permitido chamar o adapter de arquivos a partir do decoder.

## Validar no Windows (PowerShell na raiz do repositório)

1. Descompactar pacote. Contém também a revisão anterior incorporada,
   caso ainda não tenha sido aplicada.
2. Primeira vez: gerar lockfile isolada e baixar dependências (online
   uma única vez, sem instalar nenhum executável).
   
   ```powershell
   cargo generate-lockfile --manifest-path tooling/csv-poc/Cargo.toml
   cargo fetch --manifest-path tooling/csv-poc/Cargo.toml --locked
   ```

3. Formatação e validação offline:

   ```powershell
   cargo fmt --manifest-path tooling/csv-poc/Cargo.toml
   cargo fmt --manifest-path tooling/csv-poc/Cargo.toml -- --check
   cargo clippy --manifest-path tooling/csv-poc/Cargo.toml --all-targets --locked --offline -- -D warnings
   cargo test --manifest-path tooling/csv-poc/Cargo.toml --locked --offline
   cargo test --manifest-path tooling/csv-poc/Cargo.toml --release --locked --offline
   ```

17 testes de integração esperados, incluindo matriz determinística de 300
round-trips, casos de limites e erros estruturais. Contagem não significa
que foram executados. Se qualquer comando falhar, parar, compartilhar log,
não commitar ou puxar mudança na dependência para o runtime. Não usar
cargo install. A suíte principal/cross-platform CI existente permanece
inalterada; adicionar o PoC ou testes equivalentes à CI apenas depois de
gerar e validar a lockfile.

## Estado real e decisão posterior

Ambiente de preparação sem Rust/Cargo; inspeção estática e geração do
pacote verificadas, mas **não houve compilação nem testes Rust executados
aqui**. Cargo.lock isolada ausente até o usuário rodar o primeiro comando.
Os benchmarks Python anteriores continuam evidência independente de
comportamentos de referência, não de performance da Absoluta.
Após testes debug/release/Clippy, avaliar escalabilidade, corpus negativo
adicional e limites de alocação real. Se aprovação, incorporar o contrato
puro ao Core, revisar dependências/licenças, fixar lockfile do workspace
e seguir F4c.2 (schema/columns/where com lexer, parser e checker).

## Evidência posterior e migração candidata

27/12/2026: logs do autor confirmam Clippy --all-targets -D warnings, fmt --check, 17/17 em debug e release offline e geração de Cargo.lock isolada. A dependência direta é csv 1.4.0 (csv-core 0.1.13, ryu 1.0.23, serde_core 1.0.230, memchr 2.8.4, itoa 1.0.19); manter lockfiles e revisar dependências/licenças antes de habilitar execução. A partir da entrega candidata F4c.2a a implementação e os 17 testes migram para Core; a PoC histórica reexporta o mesmo codec, com um smoke. As instruções acima registram a validação do protótipo original; para a integração, seguir [F4c_2a_SINTAXE.md](F4c_2a_SINTAXE.md). Não houve benchmark da Absoluta nem auditoria independente.
