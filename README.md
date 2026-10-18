# calc

Calc is a mathematical evaluation engine and REPL written in Rust. Beyond arithmetic, it has variables, user-defined and recursive functions, files of definitions that can be loaded into a session, and a standard library written in the calculator's own language.

- **Pratt parser** for operator precedence, with implicit multiplication (`2pi`), implicit calls (`sin pi`) and method-style calls (`5.max(3)`)
- **In-place evaluation**: a function body is evaluated where it is stored, so a call copies nothing and only looks at the branch it takes
- **Tail calls run as loops**, so a function that recurses by its tail has no depth limit
- **Stack safety**: every line is solved on its own thread with a known stack, and depth is budgeted against it, so deep input reports an error instead of crashing
- **Memoisation** with dependency-aware invalidation: function results are cached, and the cache is cleared only when a function is redefined or a variable some function reads changes, so `ans` changing after every line doesn't discard it
- **Diagnostics** that point at the exact spot, through every function call and into loaded files
- **Files and a standard library**: `load` a file of definitions, see what it defined and where each name came from, and keep helpers private

## Installation

```bash
git clone https://github.com/S-Ebad/calc
cd calc
cargo run --release
```

## Usage

Run with no arguments for the REPL. Type `exit` or press Ctrl-D to leave; history is kept in `.calc` in the current directory.

```
> 2 + 3 * 4
= 14

> x = 5
= 5

> f(n) = n^2 + 1

> f(x)
= 26

> sin(pi / 2)
= 1

> fib(x) = x > 1 ? fib(x - 1) + fib(x - 2) : x

> fib(6)
= 8

> load std/std.math
Loaded std/numbers.math: mod(a, b), isEven(x), isOdd(x), frac(x), roundTo(x, n), snap(x, step), digits(x), digitSum(x)
...

> nthPrime(100)
= 541
```

Errors show where they happened, through every call on the way:

```
> area(r) = pi * sq(r)

> sq(x) = x * y

> area(2)
Resolver Error: unknown identifier 'y'
 area(2)
 ^^^^^^^ in the body of 'area'
 area(r) = pi * sq(r)
                ^^^^^ in the body of 'sq'
 sq(x) = x * y
             ^ unknown identifier 'y'
```

With arguments, each one is solved in turn, in one session, and the first error stops the rest:

```bash
cargo run --release -- "x = 3" "x^2"
```

## Docs

- [Features](features.md): operators, functions, constants, variables, statements, files, and the limits on recursion
- [Standard library](std.md): the functions in `std/` and how to write a library of your own
- [Tests](tests.md): test suite overview

## Pipeline

Each line is split into statements on `;`, and each statement goes through four stages:
* **Lexing**: raw string to tokens, with comments skipped
* **Parsing**: tokens to an unresolved AST (`RawExpr`) via a Pratt parser. Commands such as `help` and `load` are recognised before this
* **Resolving**: each node of a `RawExpr` is looked up against the current variables and functions: identifiers, constants, and calls are validated, one node at a time
* **Evaluation**: the `RawExpr` is reduced to an `f64` in place, resolving each node as it is reached. A typed expression is checked in full first; a function body is evaluated where it is stored, so a call copies nothing and only looks at the branch it takes. A call in tail position is not made from inside the body but handed back to a loop, so it takes no stack

The whole line runs on a thread with a 64 MiB stack. The limits on nesting and recursion are measured against that stack rather than whatever thread the caller is on, so they hold wherever the calculator is used from.
