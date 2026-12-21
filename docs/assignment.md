# Declaração e atribuição

Todo statement abaixo termina em `;`.

## Declaração de variáveis

```fire
var a, b = 10, 20;
var a: int, b: string = 1, "oi";   // type hint por nome
var x, y;                          // ambos nil
const a, b = 1;                    // b é uma constante nil
```

- **Valores faltando** viram `nil`, inclusive em `const` (a constante é `nil`).
  `const` continua exigindo `=`: `const a, b;` é erro.
- **Valores sobrando** são erro de compilação:
  `var a, b = 1, 2, 3;` → `too many values: 2 names but 3 values`.
  Motivo: funções retornam um único valor, então um valor a mais nunca é
  necessário e quase sempre é engano. O erro aponta o primeiro valor sobrando.
- Todos os valores são avaliados, da esquerda para a direita, **antes** de
  qualquer nome existir. Com sombreamento, `var a, b = b, a;` lê o `a` e o `b`
  de fora.
- Vale igual em funções, script, modo programa (globais), corpos de `mod` e
  corpos de `type` (cada nome vira um campo).

## Atribuição múltipla

```fire
a, b = b, a;                 // swap
x, p.x, v[i], m:n = 1, 2, 3, 4;
a, b = 1;                    // b = nil
```

- Alvos válidos: `x`, `objeto.campo`, `vetor[indice]`, `modulo:membro`.
- O lado direito é avaliado inteiro (da esquerda para a direita) antes da
  primeira atribuição. Depois os alvos são atribuídos da esquerda para a
  direita, e o objeto/índice de cada alvo é avaliado na vez dele:
  `i, v[i] = 1, 9;` atribui `i = 1` e depois `v[1] = 9`.
- Valores faltando viram `nil`; valores sobrando são erro (como na declaração).
- `a, b;` sem `=` é erro.

## Atribuição composta múltipla

```fire
a, b += 1, 2;     // a += 1; b += 2
```

Vale para `+=`, `-=`, `*=`, `/=`, `**=` e `%=`. Exige exatamente um valor por
alvo (`a, b += 1;` é erro: não há valor neutro razoável para completar). Os
valores também são todos avaliados antes: `a, b += b, a;` usa os valores
antigos de `a` e `b`.

## Retorno

Funções retornam um único valor. `return a, b;` é erro; retorne um vetor ou
objeto.

## `as` como statement

Açúcar de declaração:

```fire
import("io") as io;          // var io = import("io");
import("io") as const io;    // const io = import("io");
foo() as a, b: int;          // var a, b: int = foo();  (b = nil)
```

Um statement é uma declaração `as` quando termina exatamente em
`as [const] nome [: T] (, nome [: T])* ;`. O valor à esquerda é uma única
expressão (`x, y as a;` é erro).

## `as` em expressão: conversão

Fora dessa forma, `as` sempre converte:

```fire
var s = 1 as string;
var p = obj as Point;
var q = obj as geometria:Point;
var v = lista as [int];
f(p as Point);
p as Point == q;             // expressão (conversão), não declaração
```

O destino é sempre uma **expressão de tipo**, escrita uma única forma:
`as string`, nunca `as type string` (erro com mensagem). `as type` sozinho
converte para o tipo `type`. Chamadas e valores arbitrários não são destino
(`x as get_type()` é erro).

Observação: `p as Point;` sozinho é a forma de declaração (declara `Point`),
porque é exatamente `expr as nome;`. Para converter, use o resultado numa
expressão: `var q = p as Point;`.
