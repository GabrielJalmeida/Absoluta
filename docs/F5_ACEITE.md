# F5 — Gate final e parecer de aperfeiçoamento

**Registro de fechamento condicionado:** integrar esta revisão à main somente depois da matriz verde da F5.7a (PR #10), F5.7b (PR #11) e deste fechamento, com os jobs Windows/Linux e auditoria obrigatórios. Não publicar o repositório nem iniciar servidor/backend nesta entrega.

## Funcionalidade e autorização

- Operação nativa tipada `ai.classify` em tabela, categorias estáticas, fallback explícito, relatório de status e motivo, limites lógicos e validação separada de respostas.
- Engine fixture e replay, simulação sem efeitos reais, autorização antes de execução, capacidades de arquivos independentes.
- Catálogo padrão: `local` (Qwen3 4B via Ollama), `gemini` (Gemini 3.1 Flash-Lite), `openai` (GPT-5.4 mini). São padrões de configuração, não pesos de modelos instalados automaticamente. O autor pode selecionar outro modelo compatível.
- `list ai`, `set ai`, `show ai`; execução real experimental com `--ai` do mesmo provedor, concessões de arquivos e journal. Configuração avançada `set ai custom --model MODELO --url URL --key-env NOME` para protocolo OpenAI-compatible suportado; não significa qualquer protocolo de API universal. A chave é lida do ambiente somente na execução autorizada, não da linha de comando ou do .abs.
- Política opcional `[ai]` com `providers`, restritiva, sem substituir a concessão `--ai`. Nenhuma troca automática de provedor ou retry; falhas técnicas não são respostas semânticas. Dados enviados ao serviço remoto exigem autorização do operador.
- Transporte com destinos e limites, verificação de TLS remoto, identidade e envelopes. Restrições adicionais do custom estão em [F5_5C_CUSTOM.md](F5_5C_CUSTOM.md). O serviço local confiável precisa estar instalado e offline se o operador desejar privacidade local. O journal existente evidencia arquivos, não persistência de cada chamada de IA ou cobrança.

CI #41 em `af090ba` aprovada e integrada via PR #9 (main `434c033`): Windows 1075/1139 ativos padrão/experimental em debug e release, zero falhas, 1 symlink ignorado na matriz e aprovado separadamente; Linux 1076/1140, zero falhas e ignorados. 29 testes de avaliação Python, smoke sintético ponta a ponta da CLI e smoke de arquivos aprovados em ambos; cargo audit Linux verificou 112 dependências, sem advisory impeditivo. O inventário de licenças declaradas foi registrado no job, não é autorização para uma licença pública do projeto.

## Perfil e decisão

| Baseline, 1.000 elementos | Linux (mediana) | Windows (mediana) |
|---|---:|---:|
| Parser inclusive lexer | 94,187 µs | 183,300 µs |
| Checker | 111,940 µs | 159,600 µs |
| Execução verificada | 414,416 µs | 588,400 µs |
| Compilação e execução | 664,264 µs | 1.031,100 µs |
| XLSX puro + filtro + CSV, 10.000 linhas | 41,280 ms | 34,521 ms |

Baseline CI #46, commit `2ef9f92`, 31 amostras de linguagem/fixture/codec, 7 de documento, oráculos verificados. A reutilização de frames foi descartada: ganho marginal/inconsistente entre plataformas. A segunda comparação CI #51, commit `6fb2fc5`, confirmou o ganho de codec OpenAI, Windows 39,53% / Linux 46,86% na mediana e P95 34,09% / 52,77%. Não mudou a sintaxe ou o interpretador, não eliminou segurança, validação ou sincronização. Compilação e execução de 1.000 itens ficaram essencialmente estáveis (-0,63% Linux, +0,07% Windows na redução). Ver [F5.7b](F5_7B_CANDIDATOS.md), inclusive regressões aparentes em medições ruidosas e hipótese de frame rejeitada. O comparativo de duas revisões permanece reproduzível pelo script interno; a CI retorna ao perfil regular, sem impor para sempre o baseline de F5 a uma futura versão.

Não há afirmação de competitividade universal, economia de tokens de modelo, aceleração de inferência ou de liderança sobre Calamine. Medição física e concorrência backend serão avaliadas em F6g. Os benchmarks anteriores de CSV/JSON/XLSX continuam disponíveis e não foram substituídos por comparações semânticas diferentes.

## Fronteira de qualidade e próximos passos

Avaliações reais prévias são específicas do protocolo Python: Qwen local E07 TEST macro-F1 0,95692, 100% de respostas válidas, recall de abstenção 80% (120 exemplos). Gemini apenas smoke, 4 observações válidas, segunda tentativa interrompida por timeout. O codec Rust genérico não recebeu avaliação real E07 equivalente após a integração; nenhum resultado de qualidade OpenAI/custom foi medido com modelo real. Smoke de CLI é sintético, não teste de serviço pago ou de hardware do autor. Reservar nova qualificação real sobre corpus independente, incluindo latência e RAM/VRAM, conforme modelo, sem transformar chave paga em requisito do gate offline.

Próximo marco, conforme decisão do autor: preparar README público, guia/HTML e documentação para hospedagem, revisar licença autoral, informações sensíveis e checklist de publicação; a abertura do repositório depende de autorização e revisão específica. Depois iniciar F6 backend/API por ADR e sintaxe previamente aprovada. F5 não implica um ambiente backend pronto para produção.
