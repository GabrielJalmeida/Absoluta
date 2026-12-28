# F5.5 — Integração de IA multiprovedor

**Atualização:** F5.5a–c integradas; gate F5.6 Windows/Linux aprovado. Os exemplos de TOML propostos abaixo são históricos, não são a interface final. A interface aprovada é `list ai`, `set ai NOME`, `show ai` e `--ai NOME`; custom usa `--model`, `--url` e `--key-env`. Política restritiva `[ai] providers` conforme [aceite F5](F5_ACEITE.md).

## Objetivo

Qualquer modelo suportado por um protocolo implementado pode ser selecionado pelo operador, sem reescrever o programa Absoluta. A porta existente AiProvider/Request/Session e o contrato classify@1 são ponto de partida; a autorização e a fronteira real precisam ser revistas. A integração não é um novo recurso de gramática. Não pressupõe treinamento próprio, OpenAI obrigatório, cobrança ou acesso irrestrito à rede.

## Perfis de provedor

A configuração do host seleciona exatamente um perfil para a execução. Um perfil descreve protocolo, origem, modelo, referência de credencial, limites e capacidade. A chave por si só não identifica uma API. Os seguintes exemplos são propostas de configuração TOML, não sintaxe ou comportamento disponível:

```toml
[ai]
profile = "local"

[ai.profiles.local]
protocol = "ollama"
model = "qwen3:4b-instruct"
endpoint = "http://127.0.0.1:11434"

[ai.profiles.gemini]
protocol = "gemini"
model = "gemini-3.1-flash-lite"
credential_env = "GEMINI_API_KEY"
```

Um programa que classifica chamados não contém a chave, o host ou o modelo. A seleção ocorre fora do script, por comandos do operador. Seleção não equivale a permissão: execução real exige grant ai.invoke e autorização de destino remoto explícita do operador, respeitando política restritiva. Sem troca automática de provedor.

Famílias de protocolo, sem promessa de compatibilidade irrestrita de todas as extensões:

| Família | Escopo inicial ou posterior |
|---|---|
| Ollama nativo | Local loopback; seleção de modelo instalado explícita; rejeitar cloud implícita. Primeira integração. |
| Gemini | HTTPS origem oficial; modelo escolhido pelo operador, recursos estruturados testados; primeira integração remota. |
| OpenAI-compatible | Implementar contrato comum, endpoints autorizados (inclusive servidores locais e remotos); autenticação por perfil. Provedores com dialetos diferentes exigem teste próprio. |
| Anthropic | Adapter separado após contrato e conformance específicos. |
| Novos protocolos | Adicionar adapter com manifest/capabilities, testes e revisão de origem/credenciais/limites. |

A seleção de modelo é parâmetro de configuração validado pelo adapter. Não limitar a lista de modelos ao Qwen 4B ou Flash-Lite quando o adapter oferecer suporte verificável. Sem descoberta remota ou chamadas de teste automáticas ao iniciar. Um modelo pode não suportar JSON estruturado ou a operação solicitada; nesses casos erro tipado antes de tentar executar operação incompatível, quando a capacidade for conhecida. Caso suporte não esteja comprovado, exigir avaliação explícita; jamais fabricar resultado estruturalmente válido ou rotular fallback como sucesso.


## F5.5a.1 — catálogo e seleção nativa offline

Após CI #9 (commit 3f55d12), inicia-se a configuração pessoal de IA no host CLI. O autor aprovou a ordem verbo → recurso → valor em 28/12/2026. Os comandos abaixo substituem as prévias não integradas de `ai models`, `ai profile`, `ai list`, `ai set` e `ai status`. As formas anteriores não são aliases; os comandos existentes de outras áreas não são alterados.

```powershell
absoluta list ai
absoluta set ai local
absoluta set ai gemini
absoluta set ai local --model llama3.2:3b
absoluta set ai gemini --model gemini-3.1-flash-lite
absoluta show ai
```

- `list ai`: lista os perfis de fábrica, sem ler a configuração, instalar modelos ou acessar a rede.
- `set ai`: grava a escolha pessoal de perfil e modelo. Se o modelo for omitido, restaura o modelo de fábrica daquele perfil.
- `show ai`: mostra a preferência atual, ou o padrão local se ainda não houver arquivo. Uma configuração inválida é erro, não seleção implícita de outro provedor.

O catálogo tem dois perfis: local (Qwen3 4B Instruct via Ollama, padrão quando não houver preferência salva) e Gemini (Gemini Flash-Lite). O operador pode selecionar um identificador de modelo personalizado da família de protocolo correspondente. Não há garantia de que o identificador seja instalado, disponível, compatível ou autorizado. A seleção não autoriza inferência.

A preferência pessoal consiste exclusivamente em três campos TOML (`version`, `profile`, `model`) em `%APPDATA%/absoluta/ai-profile.toml` no Windows ou em `$XDG_CONFIG_HOME/absoluta/ai-profile.toml` (fallback `$HOME/.config/absoluta/ai-profile.toml`) nos demais sistemas. Ela é independente do projeto e sobrevive a novas execuções da CLI. A leitura é limitada a 1024 bytes, com versão e campos estritos; a escrita prepara um arquivo exclusivo no mesmo diretório, sincroniza e substitui o destino, sem fallback destrutivo. É configuração do próprio operador, não um sandbox para scripts; não há promessa de proteção contra manipulação concorrente maliciosa do diretório.

Não há leitura ou armazenamento de chaves de API, download, inferência, conexão com servidor, alteração da gramática, grants ou sessão do interpretador. Não há opções novas de execução de programas. A variável GEMINI_API_KEY é apenas metadado do perfil; não passe credenciais em nomes de modelos. A integração real futura continua condicionada à autorização explícita de destino, aos limites e à validação do modelo.

Testes candidatos: help com os três comandos aprovados (sem sintaxe antiga), rejeição de recursos desconhecidos, catálogo offline, padrão sem arquivo, persistência entre processos, restauração do modelo de fábrica, seleção personalizada, rejeição de argumentos sem eco, preservação do arquivo em erros, recuperação por `set ai` explícito, rejeição de arquivo especial e symlink (Unix), validação de versão/limites e origem fixa. A CI Windows/Linux deve confirmar a fatia antes da integração na main. OpenAI-compatible e demais famílias seguem planejadas.

## F5.5a.2 — fronteira interna de classificação e catálogo compartilhado (candidata)

Sem sintaxe adicional. Os três comandos aprovados de F5.5a.1 mantêm comportamento, formato de configuração, modelos e destinos.

- O catálogo e a validação lexical de identificadores passam a ser compartilhados entre CLI e núcleo. O escopo de transporte é tipado como local ou remoto; não representa uma permissão. A identidade, a origem fixa e a referência de credencial não são derivadas do conteúdo de um documento nem da resposta de um modelo.
- O avaliador de tabelas opera por uma interface interna de sessão de classificação, sem conhecer o provedor de replay. A implementação usa o mesmo Session e conserva pré-validação, contabilização, semântica de fallback e validação do resultado. A abstração ocorre por classificação de tabela, não por célula.
- O host instala somente um Session<ReplayProvider> explicitamente autorizado na rota de simulação. O contrato AiProvider permanece selado; nem a seleção do perfil nem grants de console ativam IA real. O checker e as entradas reais continuam negando execução com IA.
- Testes de regressão: seleção local/remota não muda o relatório de replay, não autoriza execução real e não expõe a credencial fictícia; replay independe até de uma preferência inválida. O teste do host verifica ausência e negação de sessão e isolamento da autoridade de console. Os testes do catálogo passam para o núcleo.

Não implementa HTTP, download, acesso a credenciais, nova permissão ou novo parser. As próximas fatias deverão ligar os transportes a uma autoridade explícita por destino, com protocolos e limites próprios. O autor deve aprovar qualquer comando, flag ou sintaxe pública nova antes da implementação. CI obrigatória em Windows/Linux; não declarar execução real homologada nesta fatia.

## F5.5b.1 — codecs puros de transporte (candidata)

Implementação em Rust dos envelopes de classificação para Ollama e Gemini, baseada nos formatos exercitados pelas PoCs F5.4a/b. Ainda não conecta a servidores nem lê variáveis de ambiente, e não há mudança nos comandos ou gramática.

- A origem é fixada pelo catálogo; caminhos permitidos de classificação são construídos do perfil e de identificadores validados. O corpo contém a célula selecionada, o contrato de classificação e as categorias declaradas, sem IDs de linha, outras colunas, arquivos, chaves ou ferramentas do modelo.
- O prompt se torna genérico para categorias arbitrárias; não é o prompt congelado E07 para atendimento. Não herda a qualidade medida da PoC. Requer avaliação independente de modelos e do contrato novo antes de alegar qualidade.
- Esquema estruturado com categoria enumerada ou abstenção; a validação semântica final continua separada no decoder do engine. A forma booleana do Gemini não garante true: o decoder comum deve rejeitar false. Opções de thinking específicas da PoC são aplicadas somente aos dois identificadores Flash-Lite avaliados/previstos nela; outros modelos são aceitos lexicalmente, sem promessa de compatibilidade.
- Limites independentes de corpo (64 KiB), envelope (256 KiB), profundidade JSON (16), conteúdo de resposta (limite fornecido pelo engine, até 1024 bytes), contagem de partes e tipos de métricas; rejeição de chaves duplicadas em todo o envelope, erros, truncamento, bloqueio, canais de ferramentas ou pensamentos não vazios e dados externos observados. O conteúdo bruto retornado não vira classificação até passar pelo engine.
- O codec local exige identidade declarada exata e conclusão normal; o adapter futuro deve resolver e verificar a identidade/digest local, inclusive aliases e exclusão de cloud. O codec remoto devolve versão observada; a sessão futura deve verificar estabilidade/consistência da identidade e capacidade do modelo. Nenhum codec valida tráfego, certificado ou autorização por si só.
- Próximas etapas: transporte com deadline físico, teto de resposta antes da leitura, verificação TLS e origem, sem proxy/redirecionamento/retry; autoridade explícita vinculada ao destino e modelo; preflight do programa e dos arquivos. Necessário garantir orçamento de contexto sem truncamento implícito antes de liberar modelos reais. Os testes daqui usam apenas bytes sintéticos; não demonstram egress nem capacidade real.

O autor aprovou em 28/12/2026 os argumentos `--ai local` e `--ai gemini` para a futura execução de programas. A autorização será exclusiva por execução e deverá coincidir com o perfil salvo; não haverá troca automática de provedor. O transporte e a opção ainda não estão implementados nesta fatia.

## Segurança, recursos e erro

- Perfil confiável do operador, não origem indicada pelo documento/script. Local somente loopback literal por padrão; remoto HTTPS com CA e hostname verificados; destino autorizado por perfil, segredo vinculado à origem, sem redirect, proxy implícito ou URLs embutidas no modelo. Endpoints personalizados remotos só serão liberados após validação de origem e threat model (incluindo SSRF, DNS e redirecionamento).
- Não incluir chave em .abs, configuração versionada, replay, diagnóstico, logs, argv ou relatório. Resolver env no host e tratar como segredo. Adaptadores não recebem acesso irrestrito a arquivos.
- Reusar Request: enviar só a célula designada, categorias declaradas e instrução de classificação, não caminho, tabela inteira, IDs de outras colunas ou fallback. Separar dados e instruções; sem ferramentas, navegação ou autorização derivada de resposta do modelo.
- Classify mantém decoder estrito, enum, abstenção, status e reason. Não tratar classificação como verdade nem ignorar falha de significado. Em caso de timeout ou indisponibilidade não reenviar automaticamente, não mudar de modelo/provedor e não relatar sucesso.
- Limites cumulativos locais já existentes + limite transportado por requisição/resposta, tempo total e quantidade de chamadas. Teto de saída em tokens quando suportado, contabilização dos metadados observados sem prometer preço máximo; orçamento monetário depende de mecanismo verificável de preço/cota do fornecedor. Sem autoexecução de benchmark pago.
- Sem rede no check, dry-run, simulate ou CI offline; fake e replay preservados como caminhos determinísticos. Adapters reais restritos a execução explicitamente experimental até homologação. Cancelamento local não garante interrupção do trabalho faturável remoto.
- Credencial ou perfil ausente, destino não autorizado, modelo incompatível ou orçamento esgotado: erro antes de efeito, onde verificável. Transportar metadados mínimos de falha, identidade/versão quando observadas e métricas. Não persistir prompts reais por padrão.

## Ordem de implementação

1. F5.5a: generalizar a porta de sessão no host, separar autoridade fixture/local/remota e seleção de perfil, sem egress. Preservar comportamento offline, análise estática e verificação de capacidade; testes de política, limites, isolamento e regressão da pilha.
2. F5.5b: adapter de transporte Ollama e Gemini, seleção livre de nomes válidos de modelos suportados; protocolo limitado e separação de credenciais. Testes locais de contrato, fake de transporte e erro; zero rede em CI. Medição real apenas por operador; reproduzir o read/classify/save sintético.
3. F5.5c: família OpenAI-compatible com endpoints predefinidos/explicitamente autorizados; qualificar Anthropic e demais famílias conforme compatibilidade. Não concluir suporte de uma família de API sem conformance. Endpoints personalizados separados por origem; nenhum segredo enviado para domínio escolhido por texto de programa.
4. F5.6: matriz completa Windows/Linux, lockfile e auditoria, capacidade, egress, provenance, regressões de arquivo, avaliação S4. Resultados de qualidade específicos por modelo; gate de integração independente de conta paga.
5. F5.7: perfil cumulativo de startup, interpretação, tabela, codecs, I/O e IA. Contrastar inferência a quente/frio e overhead do host em workloads pareados; não ajustar com E07 TEST já exposto. Só depois F6.

A ordem é proposta de engenharia para implementação, não afirmação de código funcionando. A escolha de modelos/provedores e os três comandos de F5.5a.1 foram aprovados pelo autor; comandos adicionais e configuração de transporte ainda precisam de aprovação. A validação da candidata depende da CI do repositório. Nenhum modelo ou provedor específico é dependência obrigatória de uso da linguagem.


## Decisão de sintaxe e sequência — 28/12/2026

O autor aprovou `set ai openai [--model MODELO]` e a forma equivalente para famílias nativas subsequentemente homologadas, com `--ai openai` na execução. Para o protocolo OpenAI-compatible personalizado, aprovou `set ai custom --model MODELO --url URL --key-env NOME_DA_VARIAVEL` e `--ai custom`. A opção `--key-env` contém somente o nome da variável de ambiente, nunca a chave. O perfil custom não é compatibilidade universal; a URL e o destino precisam de validação própria. Sem implementação de novos comandos nesta fatia. O autor autorizou merges F5 após CI Windows/Linux verde, preservando aprovações de sintaxe e privacidade do repositório.

## F5.5b.2 — transporte fixo (candidata)

Cliente HTTP experimental exclusivo no host CLI, usando ureq com TLS Rustls, sem features padrão. Origem definida pelo codec e perfil; autoridade deve coincidir com a seleção; chave Gemini apenas em cabeçalho sensível, nenhuma chave local. Sem proxy implícito, redirect, retry explícito ou decompression; limite de cabeçalhos, envelope e deadline de chamada/sessão. Não expõe o erro cru da biblioteca. Ainda não é instalado no runtime; verificação de identidade local, contexto, integração de autorização e testes de tráfego permanecem pendentes. O Cargo.lock foi gerado pelo Cargo na CI Linux, preservando todas as 75 versões anteriores e adicionando 37 pacotes (incluindo dependências específicas de plataforma). A auditoria e o build Windows/Linux ainda devem passar. A etapa temporária de bootstrap foi removida e a CI volta a operar com --locked. Testes de socket usam exclusivamente um servidor efêmero em loopback, sem modelos, chaves ou egress.
