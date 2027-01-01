# F6d.5 — Adapter filesystem/CLI de módulos locais

31/12/2026. Depois da F6d.4 caminho A, o plano indicava fechar a lacuna
sem sintaxe nova da F6d.1: o Core já tinha `ModuleProject`, `use`, `pub fn`,
privacidade, ciclos e identidade nominal, mas o CLI normal não carregava o
projeto do disco. Esta fatia implementa esse adapter contido e liga a rota
existente `absoluta check FILE.abs` a projetos locais com `use`.

Nenhuma sintaxe, palavra reservada/protegida, método, operador, comando,
flag ou vocabulário novo foi adicionado. `run` de projeto, execução de topo,
registry, dependências remotas e manifesto de projeto continuam fora.

## Superfície entregue

Exemplo versionado:

```text
examples/projects/modulos/
  app.abs
  estoque.abs
```

```powershell
absoluta check examples/projects/modulos/app.abs
```

`app.abs` importa `estoque`; `estoque.abs` define `Produto`, expõe
`pub fn consultar` e mantém `interna` privada. O check carrega somente os
módulos alcançáveis, resolve chamadas qualificadas de dependências diretas e
não executa código.

O host Rust também pode usar
`absoluta_cli::module_adapter::load_module_project(root, exports)`. A
allowlist `exports` continua separada de `pub fn`: visibilidade não concede
entrypoint nem efeito, e o Core rejeita exportação não admissível como
entrypoint puro.

## Contenção e limites

- O operador seleciona explicitamente o arquivo raiz `.abs`; o nome do
  arquivo precisa ser um identificador de módulo válido.
- Imports resolvem somente para `<identificador>.abs` irmão da raiz, no
  mesmo diretório. Subdiretórios, caminhos absolutos, `..`, glob e rede não
  são procurados.
- A leitura usa diretório aberto com `cap-std`/`cap-fs-ext`, nome exato
  incluindo caixa, abertura sem seguir symlink/reparse point e arquivo
  regular no mesmo dispositivo do diretório.
- Hardlink, symlink mesmo para alvo interno, objeto não regular, identidade
  repetida e troca por objeto inseguro são rejeitados.
- Limites do Core permanecem: 64 módulos, 32 imports por módulo, 32 exports
  allowlisted, nome de até 64 bytes, 1 MiB por fonte e 4 MiB de fontes do
  projeto. A varredura para nome exato é limitada a 4.096 entradas por
  lookup e 65.536 por projeto.
- UTF-8 inválido, fonte grande demais, módulo ausente, ciclo, import
  duplicado, colisão de caixa, chamada privada/não importada e topo
  executável produzem diagnóstico controlado.
- Diagnósticos de projeto usam nome do arquivo do módulo e posição quando há
  span; não ecoam o caminho absoluto do diretório selecionado.
- CRLF é aceito como nas demais fontes.

As dependências `cap-std`, `cap-fs-ext` e, no Windows, `winapi-util` já
existiam no lockfile para o adapter experimental. Elas passam a ser usadas
também pela rota normal de check de projeto em Windows/Unix; nenhuma versão
nova foi introduzida.

## Limites honestos

Esta fatia prova carregamento contido e check de projeto local. Ela não
prova ainda:

- execução de projeto pelo CLI ou semântica de topo do módulo raiz;
- `check --policy` para projeto, requisitos de efeitos agregados ou
  entrypoint effectful;
- manifesto de projeto, organização em subdiretórios, resolução/versionamento
  de dependências, registry ou imports remotos;
- composição geral de tipos fora da família finita homologada;
- contrato público/REST, binding path/query/header, códigos estáveis,
  Problem Details ou política final de versionamento.

Portanto o item de módulos da F6d.1 sai de parcial sem adapter para
**parcial forte/provado no recorte local contido**, mas a F6d continua não
fechada. O site público da documentação permanece intocado até o fechamento
real da fase.

## Validação

Testes novos em `crates/absoluta-cli/tests/module_project_cli.rs` cobrem:

- check humano e JSON de projeto multiarquivo com CRLF;
- exemplo versionado;
- invocação host de export allowlisted preservando model local;
- módulo ausente, subdiretório não procurado, ciclo, topo executável e
  chamada privada;
- caixa exata, raiz inválida, UTF-8 inválido e módulo grande demais;
- hardlink rejeitado;
- symlink rejeitado no Unix e teste equivalente no Windows, ignorado por
  padrão quando falta privilégio de symlink.
