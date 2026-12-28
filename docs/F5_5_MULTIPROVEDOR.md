# F5.5 — Integração de IA multiprovedor (F5.5a.1 candidata)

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

Um programa que classifica chamados não contém a chave, o host ou o modelo. Seleção fora do script; exemplos de flags possíveis (a validar no CLI real): --ai local ou --ai gemini. Seleção não equivale a permissão: execução real exige grant ai.invoke e autorização de destino remoto explícita do operador, respeitando política restritiva. Sem troca automática de provedor.

Famílias de protocolo, sem promessa de compatibilidade irrestrita de todas as extensões:

| Família | Escopo inicial ou posterior |
|---|---|
| Ollama nativo | Local loopback; seleção de modelo instalado explícita; rejeitar cloud implícita. Primeira integração. |
| Gemini | HTTPS origem oficial; modelo escolhido pelo operador, recursos estruturados testados; primeira integração remota. |
| OpenAI-compatible | Implementar contrato comum, endpoints autorizados (inclusive servidores locais e remotos); autenticação por perfil. Provedores com dialetos diferentes exigem teste próprio. |
| Anthropic | Adapter separado após contrato e conformance específicos. |
| Novos protocolos | Adicionar adapter com manifest/capabilities, testes e revisão de origem/credenciais/limites. |

A seleção de modelo é parâmetro de configuração validado pelo adapter. Não limitar a lista de modelos ao Qwen 4B ou Flash-Lite quando o adapter oferecer suporte verificável. Sem descoberta remota ou chamadas de teste automáticas ao iniciar. Um modelo pode não suportar JSON estruturado ou a operação solicitada; nesses casos erro tipado antes de tentar executar operação incompatível, quando a capacidade for conhecida. Caso suporte não esteja comprovado, exigir avaliação explícita; jamais fabricar resultado estruturalmente válido ou rotular fallback como sucesso.


## F5.5a.1 — catálogo nativo offline

Após CI #9 (commit 3f55d12), inicia-se o catálogo de perfis no host CLI. Esta fatia não muda a gramática, os grants, a sessão de replay ou a execução do interpretador.

```powershell
absoluta ai models
absoluta ai profile local
absoluta ai profile gemini
absoluta ai profile local --model llama3.2:3b
absoluta ai profile gemini --model gemini-3.5-flash-lite
```

O perfil local é a recomendação padrão do catálogo (Qwen3 4B Instruct via Ollama); Gemini Flash-Lite é o perfil remoto inicial. A seleção personalizada nesta fatia é apenas pré-visualização, não é persistida e não autoriza execução. O catálogo não instala modelos, não abre serviços, não procura chaves, não lê variáveis de credenciais e não envia informações pela rede. O nome da variável GEMINI_API_KEY é apenas metadado.

O operador pode indicar outros identificadores válidos da família selecionada; a validação sintática limita o tamanho e impede URLs ou separadores de caminho indevidos. Nomes locais evidentemente associados a cloud são rejeitados; o futuro adapter precisa verificar a identidade real do modelo local e sua capacidade. A validação do identificador não prova suporte a structured output, instalação, disponibilidade ou permissões.

Testes: catálogo, seleção sem listar credenciais, modelo personalizado, rejeição de argumentos, limites e associação fixa de origem. A CI independente deve confirmar a fatia antes da integração no main. A execução com --ai ainda deve falhar. As próximas fatias generalizam a sessão, autorização e transporte real; OpenAI-compatible e demais famílias permanecem planejadas.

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

A ordem é proposta de engenharia para implementação, não afirmação de código funcionando. A escolha de modelos/provedores foi solicitada pelo autor; detalhes de flags e configuração ainda não consolidados. A base atual disponível ao assistente contém apenas overlays parciais; obter snapshot atual completo do Rust antes de integrar e validar. Nenhum modelo ou provedor específico é dependência obrigatória de uso da linguagem.
