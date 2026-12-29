# Validação local — v0.1.0-pre-alpha

Data: 28/12/2026. Evidência: saídas de terminal fornecidas pelo operador; não constitui auditoria independente. Windows 10, PowerShell 5.1, Ryzen 5 5500, RX 6600 8 GiB, RAM 16 GB. Instalação limpa da aplicação em máquina de desenvolvimento (Rust/Cargo presentes), não de um sistema operacional novo.

## Distribuição
- Standard SHA-256: 2ab1f9f9c5990225290d4775a5e59f98e2a3983b233cbee261c45303400bb826.
- Experimental SHA-256: f2a42c0e9bbfa5b61eb8ccfc1a9866637259fa2efe8a38d34c2364430db9b68c.
- Ambos coincidiram com seus sidecars; PATH, versão CLI/Core 0.1.0 e modo registrado corretos.
- Standard: hello.abs executado, check OK, exit 0. Desinstalação removeu executável e pasta instalada, preservou programa do usuário.
- Experimental: hello.abs, list ai e show ai funcionaram. Perfil inicial local sem credencial.
- Segunda chamada duplicada do instalador foi cancelada; instalação efetivamente concluída.

## Arquivos e segurança
Projeto dedicado abaixo do diretório corrente, com entrada/ e saida/. Tentativa de executar fonte diretamente no diretório corrente rejeitada com ABS-CLI-001. files init não executa nem concede permissões. Com -r entrada -w saida, CSV tipado convertido para JSON, IDs 0001–0003 preservados. Journal confirmou fs.read e fs.write.new; status somente leitura. Falhas de IA seladas como stopped, sem saída parcial neste teste. Execuções bem-sucedidas sealed-completed. Journal não equivale a auditoria completa de IA.

## Inferência real
Ollama 0.40.26 inicialmente escutava apenas em 192.168.56.1:11434 por OLLAMA_HOST de teste anterior com VM. Absoluta exige loopback no perfil local padrão. ABS-RUN-010 Provider(Unavailable) resolvido removendo variável de usuário/sessão e reiniciando Ollama em 127.0.0.1:11434; nenhuma alteração no código da linguagem. Preservar restrição de segurança.

Programa reproduzível (dentro de projeto dedicado):
```abs
read chamados from: "entrada/chamados.csv" columns:
    text id
    text texto
classificados = ai.classify chamados column: "texto" into: ["Financeiro", "Suporte", "Outros"] as: "categoria" fallback: "Outros"
show classificados
save classificados to: "saida/classificados.json"
```
Inicializar journal com files init projeto/classificacao.abs. Executar absoluta projeto/classificacao.abs -r entrada -w saida --ai local. Para Gemini, configurar absoluta set ai gemini --model gemini-3.1-flash-lite, fornecer GEMINI_API_KEY somente no ambiente, usar cópia com saída distinta e --ai gemini como consentimento explícito. Dados fictícios enviados ao provedor remoto. Não registrar chaves.

| ID | Texto | Referência proposta | Qwen3 4B Instruct | Gemini 3.1 Flash-Lite |
|---|---|---|---|---|
|0001|Preciso da segunda via do boleto|Financeiro|Financeiro|Financeiro|
|0002|Meu computador nao liga|Suporte|Outros|Suporte|
|0003|Qual o horario de atendimento|Outros|Suporte|Suporte|
|0004|Quero solicitar um reembolso|Financeiro|Financeiro|Financeiro|
|0005|Nao consigo acessar o sistema|Suporte|Suporte|Suporte|

Qwen 3/5 (60%), Gemini 4/5 (80%) contra referência proposta; ambos 5/5 valid, reason none. Horário de atendimento é ambíguo sem definição de Suporte. Valid indica conformidade estrutural, não correção semântica. Amostra insuficiente para generalização. Ambos exportaram JSON e selaram journal.

Qwen: Vulkan, 37/37 camadas offloaded, estimativa 2742 MiB de VRAM, carga inicial 14,05 s, HTTP chat 15,28 s / 309,35 ms / 232 ms / 244,42 ms / 276,08 ms; soma 16,342 s, média quente 265,46 ms. Cinco HTTP 200. Aviso de driver AMD antigo, Vulkan funcionou. Gemini: Measure-Command total 4,9683946 s, incluindo execução e apresentação; 993,68 ms/registro amortizado. Métodos diferentes, não benchmark comparável. Não afirmar superioridade geral.

## Pendências e critérios de continuidade
- [ ] Antes da publicação pública: revisar ABS-SEM-001 em absoluta check projeto/classificacao.abs (ai.classify is analysis-only outside explicit AI replay simulation). Confirmar contrato esperado, documentar comando apropriado e testar regressão; se necessário propor correção sem alterar sintaxe/CLI sem aprovação.
- [ ] Validar Linux diretamente do código-fonte, sem instalação; registrar commit, comandos e resultados.
- [ ] Revisão final de publicação; manter repo privado até autorização explícita.
- [ ] Futuro: avaliação rotulada de centenas de exemplos, categorias com definições e casos ambíguos, macro-F1, acurácia, abstinência/fallback e validade estrutural separados; comparar modelos e prompts sob mesmos dados e condições, medir tempo total frio/quente, custo e recursos. Não otimizar com base apenas nestes cinco casos.
- [ ] Futuro: melhorar diagnóstico de indisponibilidade local e instruções de loopback sem relaxar segurança; avaliar aviso de driver separadamente.
- [ ] Futuro: validar OpenAI e Custom reais; não foram testados nesta rodada.
- [ ] Futuro: instalação em máquina sem Rust/Cargo; não alegar que esta rodada comprovou esse cenário.

Recomendação: restaurar perfil local e remover GEMINI_API_KEY da sessão após teste; execução dessa limpeza ainda não confirmada. Não modificar tag/release existente por este registro documental.
