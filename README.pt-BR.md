<p align="center">
  <img src="tooling/vscode/absoluta-language/icons/absoluta-file.png" alt="Absoluta" width="64" height="64">
</p>

<h1 align="center">Absoluta</h1>

<p align="center"><strong>Escreva a intenção. Preserve o controle.</strong></p>
<p align="center">Uma linguagem de programação em Rust para automação, dados e IA explícita.</p>

<p align="center">
  <a href="docs/STATE.md"><img src="https://img.shields.io/badge/desenvolvimento-0.1.0%20pr%C3%A9--alpha-B98A3D?style=flat-square" alt="desenvolvimento | 0.1.0 pré-alpha"></a>
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-414A53?style=flat-square" alt="MIT OR Apache-2.0"></a>
  <a href="https://github.com/GabrielJalmeida/Absoluta/actions/workflows/ci.yml"><img src="https://github.com/GabrielJalmeida/Absoluta/actions/workflows/ci.yml/badge.svg?branch=main" alt="Status da CI"></a>
</p>

<p align="center"><a href="README.md">English</a> · <strong>Português (Brasil)</strong></p>
<p align="center"><a href="https://absoluta-manual.vercel.app/">Documentação</a> · <a href="#comece-aqui">Comece aqui</a> · <a href="#a-linguagem">Linguagem</a> · <a href="#dados-sem-complicação">Dados</a> · <a href="#ia-como-parte-da-linguagem">IA</a> · <a href="#roadmap">Roadmap</a></p>

Criada por Gabriel José de Almeida, Absoluta é uma linguagem de propósito geral, concebida para reunir código legível, tipagem estática forte e efeitos explícitos. Aplicações backend são o próximo grande marco.

> [!NOTE]
> **0.1.0 · versão de desenvolvimento (pré-alpha).** Núcleo, dados, simulação e integração de IA já implementados. I/O real de arquivos e IA real são experimentais. Não é um sandbox, um serviço pronto para produção ou uma linguagem backend completa. A especificação ainda pode evoluir.

[Documentação online (EN / PT-BR)](https://absoluta-manual.vercel.app/) · [Fonte HTML](docs/ABSOLUTA_MANUAL.html) · [Estado e histórico](docs/STATE.md) · [Roadmap backend](docs/ROADMAP_BACKEND.md) · [Contribuir](CONTRIBUTING.md) · [Segurança](SECURITY.md)

| Capacidade | Estado atual de desenvolvimento |
|---|---|
| Núcleo | Verificação estática, funções, controle de fluxo e execução |
| Dados e simulação | CSV/JSON tipados, leitura XLSX restrita, inspeção limitada e simulação reproduzível |
| Efeitos reais | Acesso experimental a arquivos e provedores de IA com autorização explícita |
| Backend e APIs | Planejado para F6 |

## Comece aqui

Veja o [guia de instalação](docs/INSTALL.md#instalação-em-português) para os candidatos de instalador Windows, ZIP portátil e TAR.GZ Linux. Os downloads públicos serão disponibilizados após o gate de lançamento.

Crie `hello.abs`:

```abs
show "Hello, World!"
```

A partir de um checkout do projeto, com Rust/rustup e a toolchain do arquivo `rust-toolchain.toml` disponíveis:

```powershell
cargo fetch --locked
cargo build -p absoluta-cli --release --locked --offline
.\target\release\absoluta.exe hello.abs
```

No Linux: `./target/release/absoluta hello.abs`. Para instalação local no PATH pelo Cargo: `cargo install --path crates/absoluta-cli --locked`. Os comandos abaixo supõem que a CLI foi instalada no PATH; caso contrário, use o caminho do executável compilado. Não há necessidade de um modelo de IA para executar um programa comum.

## A linguagem

```abs
fn multiplicar(a, b):
    return a * b

numeros = [10, 20, 30]
for numero in numeros:
    show multiplicar(numero, 2)
```

- Tipos escalares `int`, `float`, `text`, `bool`; listas homogêneas, funções simples e assinaturas explícitas.
- Inferência estática, variáveis com tipo fixo, escopo lexical, controle de fluxo, interpolação, entrada e saída.
- Análise antes da execução, diagnóstico e orçamento de recursos. A IA e serviços externos não são determinísticos.

## Dados sem complicação

```abs
read clientes from: "entrada/clientes.csv" columns:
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

CSV/JSON tipados, leitura XLSX restrita e conversão para CSV/JSON. Identificadores textuais como `0001` permanecem texto. Sem escrita XLSX, fórmulas ou promessa de compatibilidade geral com Excel.

Não conhece as colunas do documento?

```abs
inspect clientes from: "entrada/clientes.xlsx"
show clientes sheets

inspect clientes from: "entrada/clientes.xlsx" sheet: "Clientes"
show clientes columns
show clientes
```

O resultado de `inspect` é um documento exploratório (não uma tabela tipada), com prévia limitada. Nenhum arquivo do usuário é modificado pela inspeção.

Experimente sem acessar arquivos reais:

```powershell
absoluta simulate examples/data/csv_simulation.abs --with examples/simulations/clientes.toml
absoluta simulate examples/data/document_inspection.abs --with examples/simulations/inspecao.toml
```

## IA como parte da linguagem

```abs
read chamados from: "entrada/chamados.csv" columns:
    text id
    text texto

classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
show classificados
save classificados to: "saida/classificados.csv"
```

Simule as respostas com fixtures reproduzíveis — sem instalar modelos, credenciais ou realizar chamadas de rede:

```powershell
absoluta simulate examples/data/ai_classify_simulation.abs --with examples/simulations/chamados-ai.toml
```

Seleção de provedor (configuração pessoal, sem download nem chamada):

```powershell
absoluta list ai
absoluta set ai local
absoluta set ai gemini --model gemini-3.1-flash-lite
absoluta show ai
```

| Perfil | Modelo padrão | Requisito de execução real |
|---|---|---|
| local | qwen3:4b-instruct | Ollama local confiável, modelo previamente instalado |
| gemini | gemini-3.1-flash-lite | `GEMINI_API_KEY`, acesso e consentimento remoto |
| openai | gpt-5.4-mini | `OPENAI_API_KEY`, acesso e consentimento remoto |
| custom | Escolhido pelo operador | Endpoint/modelo compatível com Chat Completions e JSON |

Configuração avançada: `absoluta set ai custom --model MODELO --url URL --key-env NOME_DA_VARIAVEL`. Veja [restrições do perfil custom](docs/F5_5C_CUSTOM.md). Nenhum modelo é distribuído junto à linguagem; disponibilidade, qualidade, custo e compatibilidade variam. Não coloque chaves no código, nos argumentos ou no Git. A preferência não autoriza execução e não há troca automática de provedor.

## Execução experimental com efeitos reais

Compile explicitamente:

```powershell
cargo build -p absoluta-cli --features experimental-files --release --locked --offline
```

Use o binário recém-compilado (não uma instalação antiga). Prepare um projeto descartável com `projeto/programa.abs`, diretórios `entrada` e `saida` e dados fictícios adequados ao programa:

```powershell
.\target\release\absoluta.exe files init projeto/programa.abs
.\target\release\absoluta.exe projeto/programa.abs -r entrada -w saida
.\target\release\absoluta.exe files status projeto/programa.abs
```

Os caminhos de dados são relativos à fonte. Arquivos são criados sem sobrescrever destinos; inspect requer leitura, não escrita. O journal registra operações de arquivo, não representa rollback ou trilha completa de IA. Para o exemplo de classificação, após selecionar o perfil local e preparar Ollama/modelo, use `--ai local` na execução acima. Para a nuvem, selecione o perfil e conceda `--ai` correspondente **somente se aceitar o envio do texto e eventual cobrança**. Política opcional restringe, não concede autoridade.

Use apenas dados de teste e projetos confiáveis: execução experimental não é sandbox nem proteção contra todos os ataques. Veja [contrato F5](docs/F5_ACEITE.md) e [política de IA](docs/F5_5C_OPENAI.md).

## Ferramentas

| Comando | Uso |
|---|---|
| `absoluta programa.abs` / `absoluta run programa.abs` | Executar |
| `absoluta check programa.abs` | Verificar tipos e requisitos de efeitos sem executar, inclusive programas experimentais com arquivos e IA |
| `absoluta simulate programa.abs --with fixture.toml` | Simular efeitos |
| `absoluta check programa.abs --format json` | Diagnósticos estruturados e requisitos de efeitos potenciais |
| `absoluta --help` / `absoluta --version` | Comandos e versão |
| `absoluta tokens programa.abs` / `ast` / `lowered` | Inspeção de desenvolvimento |

## Qualidade e desempenho

F5 encerrada na CI #55 (commit `637cbe4`), Windows e Linux. Evidência F5.6: 1.075/1.139 testes ativos padrão/experimental em Windows; 1.076/1.140 em Linux, sem falhas (symlink Windows validado à parte). Auditoria de dependências sem advisories impeditivos naquele gate.

A leitura XLSX passou por otimizações medidas; a F5.7 reduziu a mediana do preparo isolado do codec OpenAI em 39,53% (Windows) e 46,86% (Linux), sem afirmar aceleração da inferência.

**Comparativo histórico XLSX → CSV — 10.000 linhas**

| Implementação | Mediana |
|---|---:|
| **Absoluta** | **117,816 ms** |
| Calamine | 99,500 ms |
| OpenPyXL | 606,981 ms |
| Pandas/OpenPyXL | 1.065,076 ms |

**Não há alegação de liderança universal.** Tempos dependem do corpus, garantias, versão e máquina; benchmark puro e tempo de CLI não são intercambiáveis.

- [Comparativo histórico e protocolo](docs/F4d_6E_COMPARATIVO.md)
- [Fechamento de dados](docs/F4d_ACEITE.md)
- [Resultados e limitações da IA e aperfeiçoamento](docs/F5_ACEITE.md)

A avaliação real anterior do Qwen (PoC Python E07) obteve macro-F1 0,957 em 120 exemplos; Gemini teve apenas um smoke completo de quatro casos. Adapters Rust reais, OpenAI e custom ainda requerem qualificação empírica ampla; a CI usa transportes sintéticos.

## Arquitetura e contribuições

```text
.abs → Lexer → Parser → Lowering → Resolver → Checker → Interpretador
                                                         │
                              capacidades explícitas → RuntimeHost
```

- `crates/absoluta-core`: análise, tipos, execução e codecs.
- `crates/absoluta-cli`: CLI, host, configuração, autorizações e adapters experimentais.
- `examples/`: exemplos e ambientes simulados; `docs/`: contratos, decisões e evidências.
- `tooling/`: protótipos, avaliações, benchmarks e reconhecimento de arquivos no VS Code.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo test --workspace --features absoluta-cli/experimental-files --release --locked --offline
```

## Roadmap

F0–F5: fundamentos, execução, segurança experimental, dados e IA. **Próximo: F6**, ferramentas para desenvolvimento, servidor HTTP, APIs, persistência, autenticação, operação e aplicação ERP de referência. Nenhum desses recursos backend é prometido como já disponível. Veja [roadmap detalhado](docs/ROADMAP_BACKEND.md).

## Licença

Copyright © 2026 Gabriel José de Almeida. Código e documentação próprios da Absoluta licenciados, à escolha do destinatário, sob [MIT](LICENSE-MIT) ou [Apache-2.0](LICENSE-APACHE). Componentes de terceiros e suas respectivas licenças/avisos não são relicenciados.
