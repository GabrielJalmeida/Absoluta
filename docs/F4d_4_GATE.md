# F4d.4 — Gate de entrada: leitura XLSX

27/12/2026 | gate incremental; leitura e inspeção real experimental aprovadas no Windows; CI pendente.

## Estado e dependências

F4d.1–3 aprovadas localmente no Windows; a matriz F4d.3 observada
teve 907 ativos padrão e 950 experimentais em debug/release, zero
falhas, um ignorado por configuração e exit 0. Commit/push c140d6d e CI #6 Success em 6m29s confirmados pelo autor. Gate de entrada aprovado para pesquisa. [F4d.4a](F4d_4A_PESQUISA.md) concluída; Contrato aprovado pelo autor. [F4d.4b](F4d_4B_POC_XLSX.md) PoC ZIP/XML isolada aprovada em 39/39 testes nos dois modos e Clippy Windows; audit exit 0 confirmado posteriormente. [F4d.4c](F4d_4C_DECODER_XLSX.md) decoder isolado aprovado localmente (92/92 debug/release, Clippy limpo, audit exit 0). [F4d.4d.0](F4d_4D0_INTEGRIDADE_XLSX.md) reforço de framing/consumo do stream aprovado localmente (104/104 debug/release, audit exit 0, inventário e perfil recebidos). [F4d.4d.1](F4d_4D1_CORE_XLSX.md) integração pura aprovada no Windows (921/964 padrão/experimental). F4d.4d.2 sintaxe e simulação aprovadas no Windows (938/981 ativos padrão/experimental, zero falhas). [F4d.4e](F4d_4E_EXECUCAO_XLSX.md) aprovada localmente no Windows (947/997 ativos padrão/experimental; zero falhas, um ignorado e exit 0 nos quatro modos; Clippy e smoke aprovados). CI do checkpoint ainda não confirmada.

## Direção já aprovada

Preservar a representação canônica de tabela e a sintaxe decidida
em [F4d_DECISOES.md](F4d_DECISOES.md). Apenas leitura XLSX com aba
explicitamente indicada; converter a tabela para CSV ou JSON pelos
mecanismos existentes se a futura PoC for aprovada. Não implementar
escrita XLSX, edição de planilhas, cálculo de fórmulas, datas ou
inferências monetárias nesta etapa. Não criar permissões implícitas.

## Pesquisa e PoC

A pesquisa deve preceder a escolha da biblioteca; nenhum fornecedor,
dependência, benchmark ou resultado de segurança é antecipado.

- Comparar candidatas, incluindo Calamine, openpyxl e pandas
  (identificar o engine XLSX efetivamente usado no último caso).
- Levantar comportamento e documentação oficial para tipos, seleção
  de aba, fórmulas e valores cacheados, células ausentes, datas,
  erros, links externos, macros e arquivos criptografados.
- Investigar limites demonstráveis de entrada ZIP, expansão efetiva
  agregada e individual, contagem de entradas, dimensões e células,
  textos e custo de CPU/memória. Metadados não bastam como prova de
  tamanho efetivo. Fixture de expansão deve permanecer pequena e
  controlada; não gerar carga perigosa.
- Verificar licenças, dependências transitivas, advisories e
  compatibilidade Windows/Linux antes de recomendar integração.
- Medir conformidade primeiro, e apenas comparar tempo/memória
  depois de confirmar conteúdo tipado equivalente.
- Começar com PoC isolada sem I/O ambientado no Core, conectividade
  externa, efeito real ou acesso a arquivos do usuário.

## Critérios de saída

Apenas se os limites e rejeições puderem ser demonstrados, integrar
a leitura ao mesmo pipeline de tipos, simulação e autorização,
incluindo preflight dos alvos e journal experimental. Entrada
indevida não deve gerar publicação de saída. Se a segurança de
processamento proposta for insuficiente, manter XLSX indisponível,
documentar a limitação e revisar com o autor; não reduzir o contrato
para forçar homologação.

F4d.5 permanece a etapa de regressão, benchmarks, licenças e aceite
RF11 no recorte comprovado. Não alegar que XLSX está disponível
nem que a linguagem supera outras ferramentas sem evidência.

Gate seguinte: [F4d.5a benchmarks](F4d_5A_BENCHMARKS.md); [F4d.4f.3 inspeção real experimental](F4d_4F3_EXECUCAO_INSPECT.md) aprovada no Windows (994/1050); F4d.4f.1 aprovado (960/1010) e F4d.4f.2 simulação/correção de pilha aprovada no Windows (986/1036), completar [F4d.4f inspeção](F4d_4F_INSPECAO.md) e completar o aceite de F4d.5 antes de F5.

F4d.5a baseline aprovado ([parecer](F4d_5_PARECER.md)); por decisão do autor, F4d.6a–e otimização baseada em evidências precede encerramento RF11 e F5.
