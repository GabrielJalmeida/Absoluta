# F4d.6i — gramática literal especializada dos atributos XML

## Entrada

F4d.6g: ganho pareado Core puro de 6,15% a 10 mil linhas e 120
ativos PoC em Debug/Release. F4d.6h funcionalmente aprovada no
Windows; a comparação ponta a ponta não comprova ganho transversal.
A variante com empréstimos de handles não é consolidada: reverter
os três arquivos do adapter e o arquivo de testes aos originais
entregues antes de F4d.6h. Preservar benchmark, relatórios e histórico.
O decoder F4d.6g permanece.

## Otimização proposta

O corpus XLSX possui uma alta frequência de tags row, c e tags
sem atributos. O guard e o decoder invocam a validação lexical de
atributos, duas vezes por elemento. Esta alteração é restrita a
xml.rs e explora uma gramática fechada e pequena, não um parser
XML permissivo:

- atributo vazio literal de qualquer elemento (validações do
  elemento, raiz e namespace continuam no chamador);
- nome exato row ou c e um r entre aspas duplas, após um único
  espaço ASCII;
- opcionalmente spans (row), t ou s (c), um único espaço, chaves
  fixas e valores ASCII explicitamente limitados; nenhum terceiro
  atributo, sufixo ou caractere fora da gramática;
- no máximo 64 bytes brutos e valores limitados a 15/20 bytes.
  Essas são condições para usar a especialização, não novos
  limites do formato. Qualquer caso diferente usa a rotina
  completa anterior sem consumir prefixos nem descartar informação.

O conjunto aceito pela especialização é subconjunto explícito
da gramática de atributos já aceita. Os nomes são fixos e distintos,
valores não contêm referências, controles proibidos, <, aspas
internas ou namespaces. Não há conversão de caracteres nem cópia
para os casos literais; o mapa guarda Cow::Borrowed. O guard
comprova essas mesmas propriedades pela gramática, conservando
a rotina de validação geral para todos os outros casos. A validação
semântica continua no scanner de worksheet, incluindo coordenadas,
estilos, tipos, limites, fórmulas, namespace, contagem de eventos,
XML malformado, CRC e integridade física. As duas passagens XML
permanecem; não é ainda a arquitetura de passagem única.

A API BytesStart::attributes_raw() de quick-xml retorna o conteúdo
bruto dos atributos incluindo o espaço após o nome
(https://docs.rs/quick-xml/latest/quick_xml/events/struct.BytesStart.html).
O código usa a versão já fixada pelo projeto, sem dependências
adicionais. A compilação na versão efetivamente instalada deve
ser confirmada nos testes Windows/CI.

## Gate

Quatro testes novos: equivalência de atributos literais e valores
emprestados; fallback integral de sufixos, duplicatas, aspas,
entidades, namespaces, whitespace, controles e tamanhos; mutações
ASCII por inserção/substituição/remoção em cada posição das formas
comuns comparadas ao parser anterior; erros de guard após prefixo
de dados válido (fórmula, namespace especial, duplicata e referência
inválida). Suite anterior inteira continua ativa (expectativa:
124 ativos PoC, um perfil manual ignorado por configuração,
não afirmar aprovação até o resultado). O rollback do adaptador
remove três testes específicos de F4d.6h; os testes de segurança
anteriores permanecem. Reexecutar smoke e Clippy de ambos modos.

O comparador puro reutiliza o mesmo exemplo Rust, oráculos de
tipos, ordem, proveniência e bytes CSV, dois snapshots separados
e builds locked/offline. Isola exatamente xml.rs, com o adaptador
F4d.6g em ambos; cinco pares alternados, sete amostras internas
por tamanho/perfil; dois aquecimentos, hashes registrados. Três
testes Python do harness aprovados na preparação. Sem Rust neste
ambiente de preparação: compilação e desempenho reais pendentes.
Comparação de workload puro não prova liderança de ponta a ponta.

## Execução PowerShell

    cargo fmt --manifest-path tooling/xlsx-poc/Cargo.toml;
    cargo fmt --all;
    cargo clippy --manifest-path tooling/xlsx-poc/Cargo.toml --all-targets --locked --offline -- -D warnings;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --locked --offline --quiet;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --quiet;
    cargo test --manifest-path tooling/xlsx-poc/Cargo.toml --release --locked --offline --lib profiling::profile_xlsx_phases -- --exact --ignored --nocapture;
    python -B -m unittest discover -s tooling/benchmarks -p test_compare_xml_attributes.py -v;
    $result = Join-Path "$HOME\Downloads" ("absoluta-f4d6i-" + [guid]::NewGuid().ToString("N") + ".json");
    python -B tooling/benchmarks/compare_xml_attributes.py --output $result;

## Resultado Windows — 28/12/2026

Logs do autor: 124 ativos em Debug e Release na PoC XLSX, zero falhas,
um perfil ignorado por configuração e executado separadamente com
sucesso. Clippy PoC e os três testes Python do comparador aprovados.
Relatório original: [F4d_6I_RESULTADOS_WINDOWS.json](F4d_6I_RESULTADOS_WINDOWS.json).

| Linhas | F4d.6g (ms) | F4d.6i (ms) | Redução |
|---:|---:|---:|---:|
| 100 | 0,8823 | 0,7529 | 14,67% |
| 1.000 | 5,1076 | 3,9933 | 21,82% |
| 10.000 | 47,1453 | 35,7999 | 24,06% |

Medianas do workload puro read/filter/save, cinco pares de execuções
alternadas, sete amostras internas. Não são tempos de CLI nem comparação
direta com Calamine. Perfil do decode tipado a 10 mil linhas:
76,1366 ms em F4d.6a e 33,9734 ms em F4d.6i, redução de 55,38%
entre perfis não pareados. Não misturar esses números ao benchmark
ponta a ponta.

O autor decidiu adiar novos refinamentos após a meta do produto.
Preservar a F4d.6i e o rollback de F4d.6h; avaliar compartilhamento de
eventos XML e análise de ports no futuro, sem reduzir garantias.
[Gate funcional final F4d](F4d_ACEITE.md) e CI pendentes; a revisão
inicial da F5 foi preparada, sem implementação de IA nesta entrega.
