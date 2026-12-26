# Visualizador de sorts


```bash
cargo run --release              # abre a janela
cargo run --release -- --verificar   # roda cada sort uma vez no terminal, sem janela
```

Precisa de `clang`, `rustc`, `python3` e `blood` no PATH (o `blood` também é procurado em `~/.blood/bin`). O `clang` é obrigatório; sem um dos outros, só a linguagem correspondente deixa de funcionar. Só funciona em Linux x86_64 (ver "Como funciona").

## As duas abas

**Animação.** Escolha o sort, o N, o tipo de entrada e aperte **▶ Executar**. Em Linguagens, marque quais aparecem (de 1 a 4); as desmarcadas não são executadas. Todos os quadros recebem exatamente o mesmo vetor. Cada passo é um acesso ao vetor: amarelo é leitura e vermelho é escrita. Quando o sort termina, as barras ficam verdes se o vetor ficou ordenado. Embaixo aparece a tabela das linguagens com leituras, escritas e total de acessos.

**Comparação de tempo.** Mede o tempo real com o código otimizado (C com `clang -O3`, Rust com `opt-level=3`, Blood com `--opt 3`) para vários N. O Python roda no interpretador, então fica bem mais lento: marque "escala log" para ver todos no mesmo gráfico. O C é compilado com clang, e não com gcc, porque o clang usa o mesmo LLVM do `rustc` e é ele que gera o código do Blood: assim a diferença medida vem das linguagens, e não de compiladores diferentes. Cada ponto é a mediana de várias repetições, depois de uma rodada de aquecimento. Dá para medir só o sort escolhido ou todos de uma vez. No gráfico, a roda do mouse dá zoom, arrastar move e dois cliques voltam ao gráfico inteiro.

## O que o visualizador espera dos arquivos

Um arquivo por sort, com o mesmo nome em todas as pastas (`C/BubbleSort.c`, `Rust/BubbleSort.rs`, `Python/BubbleSort.py` e `Blood/BubbleSort.blood`). Arquivo vazio aparece como "ainda não implementado". Assinaturas aceitas:

| C | Rust |
| - | ---- |
| `void f(int *V, int N)` | `fn f(v: &mut [i32])` ou `fn f(v: &mut Vec<i32>)` |
| `void f(int *V, int inicio, int fim)` | `fn f(v: &mut [i32], n: usize)` |
| | `fn f(v: &mut [i32], inicio: usize, fim: usize)` |
| | `fn f(v: &[i32]) -> Vec<i32>` (devolve um vetor novo) |

| Python | Blood |
| ------ | ----- |
| `def f(V)` | `fn f(mut v: [i32])` |
| `def f(V, N)` | `fn f(mut v: [i32], n: u64)` |
| `def f(V, inicio, fim)` | `fn f(mut v: [i32], inicio: u64, fim: u64)` |
| qualquer uma, com `return` de uma lista nova | `fn f(v: [i32]) -> Vec<i32>` (devolve um vetor novo) |

- O vetor pode ser `int`, `long`, `unsigned` etc. em C, ou qualquer inteiro em Rust (`i32`, `i64`, `usize`...) e em Blood (`i32`, `u64`...). Genérico (`fn f<T: Ord>(v: &mut [T])`) também funciona.
- A função chamada é a que tem o nome do arquivo (`QuickSort` → `quickSort` ou `quick_sort`). Se nenhuma tiver, ela é a única que nenhuma outra função do arquivo chama. Funções auxiliares (`particiona`, `merge`, `troca`...) podem existir à vontade.
- Para `(v, inicio, fim)`, a caixa **fim = n−1** escolhe se `fim` é o último índice (marcada) ou uma posição depois dele.
- Se o arquivo tiver um `main`, ele é ignorado. Em Python, deixe os testes dentro de `if __name__ == "__main__":`; o que estiver solto no arquivo é executado.
- Em Python, parâmetros com valor padrão (`ini=0`) não são passados.
- Em Blood, o vetor precisa ser `[i32]`, e não `Vec<i32>`.

## Como funciona

O vetor fica numa região de memória própria, sem permissão de acesso enquanto o sort roda. Cada leitura ou escrita faz o processador parar (`SIGSEGV`). O rastreador anota o acesso, libera só aquela instrução (Trap Flag do x86_64) e protege de novo. Por isso o código não precisa de nenhuma alteração: o `V[i] > V[i+1]` vira duas leituras na animação.

Em Python isso não funciona, porque a lista guarda ponteiros, e não os números. Lá o sort recebe uma lista especial que anota cada `V[i]` lido ou escrito. Fatias (`V[:m]`) contam uma leitura por elemento e viram listas comuns, sem rastreamento.

Importante saber:

- **A contagem de acessos é do código sem otimização** (`-O0` / `opt-level=0` / `--opt 0`). Ela mostra o que o seu código pede. Com otimização, o compilador guarda valores em registradores e acessa menos a memória. Para comparar velocidade, use a aba de tempo.
- **Acesso fora do vetor não derruba o programa.** Há uma página de guarda antes e depois do vetor: ler `V[N]` ou `V[-1]` aparece como aviso "acesso fora do vetor", com o índice. Isso vale para C. Rust, Python e Blood param no acesso, e o erro aparece no quadro da linguagem (em Python, `V[-1]` é válido: é o último elemento).
- Loop infinito para no tempo limite (15 s na animação). Crash, `panic` e erro de compilação aparecem no painel da linguagem.
- O rastro guarda no máximo 4 milhões de acessos; depois disso o sort termina sem animação.

## Arquivos

- `src/detectar.rs`: lê os arquivos e descobre a função e a assinatura.
- `src/runner.rs`: compila e executa os runners, e lê a saída.
- `src/app.rs`: a janela (egui).
- `runtime/vt_trace.c`: o rastreador e o gerador de entradas (usado por C, Rust e Blood).
- `runtime/runner_c.c`, `runtime/runner_rs.rs`, `runtime/runner_py.py`: o programa que chama o sort, em cada linguagem.
- `runtime/runner_blood.c`: liga o sort em Blood ao runner do C.
- Os binários gerados ficam em `target/vt/` e são reaproveitados enquanto o arquivo do sort não mudar.
