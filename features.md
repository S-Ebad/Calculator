# Features

## Operators

| Operator | Description                        |
|----------|------------------------------------|
| `+`      | Addition                           |
| `-`      | Subtraction / unary negation       |
| `*`      | Multiplication                     |
| `/`      | Division                           |
| `%`      | Remainder, with the sign of the left side (`-7 % 3` is `-1`) |
| `^`      | Exponentiation (right-associative) |
| `!`      | Factorial (postfix), for whole numbers up to `170!` |
| `=`      | Variable assignment                |
| `==`     | Is equal                           |
| `!=`     | Not equal                          |
| `<`      | Less than                          |
| `>`      | Greater than                       |
| `<=`     | Less than or equal to              |
| `>=`     | Greater than or equal to           |
| `&&`     | Logical AND                        |
| `\|\|`   | Logical OR                         |

## Constants

| Name     | Value                              |
|----------|------------------------------------|
| `pi`     | π                                  |
| `e`      | Euler's number                     |
| `tau`    | 2π, a full turn in radians         |
| `phi`    | The golden ratio, (1 + √5) / 2     |
| `inf`    | Infinity                           |
| `true`   | Boolean true (evaluates to `1`)    |
| `false`  | Boolean false (evaluates to `0`)   |


## Built-in Functions

| Function              | Description                                        |
|-----------------------|----------------------------------------------------|
| `sin(x)`              | Sine (radians)                                     |
| `cos(x)`              | Cosine (radians)                                   |
| `tan(x)`              | Tangent (radians); errors at asymptotes            |
| `asin(x)`             | Arcsine                                            |
| `acos(x)`             | Arccosine                                          |
| `atan(x)`             | Arctangent                                         |
| `atan2(y, x)`         | Angle of the point (x, y), in the right quadrant   |
| `sinh(x)`             | Hyperbolic sine                                    |
| `cosh(x)`             | Hyperbolic cosine                                  |
| `tanh(x)`             | Hyperbolic tangent                                 |
| `sqrt(x)`             | Square root; `sqrt(x, n)` for nth root             |
| `cbrt(x)`             | Cube root                                          |
| `pow(x, n)`           | x raised to the power n                            |
| `log(x)`              | Log base 10; `log(x, b)` for arbitrary base        |
| `ln(x)`               | Natural log                                        |
| `exp(x)`              | e^x                                                |
| `abs(x)`              | Absolute value                                     |
| `floor(x)`            | Round down                                         |
| `ceil(x)`             | Round up                                           |
| `round(x)`            | Round to nearest                                   |
| `trunc(x)` / `int(x)` | Truncate decimals toward zero                      |
| `recip(x)`            | 1/x                                                |
| `clamp(x, min, max)`  | Clamp value to range                               |
| `max(a, b, ...)`      | Maximum of two or more arguments                   |
| `min(a, b, ...)`      | Minimum of two or more arguments                   |
| `gcd(a, b)`           | Greatest common divisor                            |
| `lcm(a, b)`           | Least common multiple                              |
| `rad(x)`              | Degrees to radians                                 |
| `deg(x)`              | Radians to degrees                                 |

More functions, written in the calculator itself, are in the [standard library](std.md).

## Logic

There is one kind of value, a number. A comparison gives `1` or `0`, and anywhere a condition is expected, any nonzero number is true. `&&` and `||` give `1` or `0` as well.

```
> 5 == 5
= 1

> 2 && 3
= 1

> 1 < 2 && 2 < 1
= 0
```

Both sides of `&&` and `||` are always evaluated, so `0 && (1/0)` is still a division by zero. To evaluate only one side, use the conditional operator below.

## Ternary
```
cond ? then : else
```

Only the branch that is taken is evaluated.

```
> 1 > 0 ? 10 : 20
= 10

> x = -5
> x >= 0 ? x : -x
= 5
```

## Variables

Assign with `=`. The special variable `ans` always holds the last result and is read-only.

```
> x = 5
= 5

> x * 2
= 10

> ans + 1
= 11

> ans = 10
Parse Error: cannot assign to 'ans'
 ans = 10
 ^^^ 'ans' always holds the last result and can't be reassigned
```

A name is either a variable or a function, never both: assigning to a function's name, or defining a function with a variable's name, is an error.

## Implicit Syntax

Parentheses and function calls can often be omitted for brevity.

**Implicit multiplication**: a number or closing paren followed by an identifier or opening paren:
```
2pi        → 2 * pi
3(x + 1)   → 3 * (x + 1)
(2 + 3)4   → (2 + 3) * 4
```

**Implicit function calls**: a function followed by a single number or name, which becomes its argument:
```
sin pi     → sin(pi)
sqrt2      → sqrt(2)
abs -5     → abs(-5)
3sin pi    → 3 * sin(pi)
```

Letters that run together are one name, so `sinpi` is an unknown identifier rather than `sin(pi)`.

## User-defined Functions
define with `name(param1, param2, ...) = body`.

```
> f(x) = x ^ 2 + 1

> f(4)
= 17

> f2
= 5

> 2f2
= 10

> g(x, y) = sqrt(x^2 + y^2)

> g(3, 4)
= 5

> g(0)
Resolver Error: function g takes 2 argument(s) but got 1
 g(0)
 ^^^^
```

Functions use dynamic scoping: globals are resolved at call time, not definition time, and only in the branch a call actually takes. A wrong number of arguments to a built-in is the exception: it can never become right, so it is rejected when the function is defined. Redefining a function replaces the previous definition.

```
> f(x) = g(x)

> g(x) = 2x

> f(10)
= 20

> x = 10

> f(y) = x + g(y)

> f(10)
= 30
```

A body sees its own parameters and the globals, but not the parameters of the function that called it. A name should mean the same thing whoever calls the function, so pass a value on as an argument instead.

Results are cached, so a function called again with the same arguments answers at once. The cache is cleared when a function is redefined, or when a variable that some function reads changes.

## Recursion and Loops

A function can call itself. How deep that may go depends on where the call is.

**A call in tail position** is the last thing its function does: its result is returned unchanged, such as a whole body, or either branch of a `?:` that is itself in tail position. Such a call takes no stack, because instead of going one level deeper the evaluator replaces the arguments and goes round again. So a function written this way can loop as long as it needs to:

```
> sumTo(n, acc) = n == 0 ? acc : sumTo(n - 1, acc + n)

> sumTo(100000, 0)
= 5000050000
```

This works between functions too: a function whose tail calls another, which calls back the first, is a loop as well.

A chain of tail calls that hasn't produced a value after 500,000 calls is stopped, since it is most likely never going to:

```
> forever(x) = forever(x + 1)

> forever(0)
Eval Error: possible infinite loop: gave up after 500000 calls
 forever(0)
 ^^^^^^^^^^ in the body of 'forever'
 ... 499999 tail call(s) ...
 forever(x) = forever(x + 1)
              ^^^^^^^^^^^^^^ in the body of 'forever'
 forever(x) = forever(x + 1)
              ^^^^^^^^^^^^^^ possible infinite loop: gave up after 500000 calls (this call never reached a value)
```

**Any other call** has to wait for its result before it can finish, as in `x * fac(x - 1)`, so it does take stack. These calls can nest 1000 deep:

```
> fac(x) = x <= 1 ? 1 : x * fac(x - 1)

> fac(10)
= 3628800

> fac(2000)
Eval Error: recursion limit has been reached
```

To go deeper, carry the running result as an extra parameter, so the recursive call is the last thing the function does, as `sumTo` does above. The [standard library](std.md) is written this way, with the extra parameters hidden in [private](#private-names) helpers.

An expression nested too deeply, such as thousands of parentheses, is also reported as an error rather than overflowing the stack.

## Parameter Shadowing
Inside a function's body, a parameter shadows anything of the same name: a variable, a user-defined function, or a built-in. The name refers to the value passed in, wherever it appears in the body.
```
> f(x) = 2x

> x = 10

> g(f) = f - 2*3

> g(x)
= 4

> f(x)
= 20
```
Outside the body nothing changes, so `f` is still the function. Constants (`pi`, `e`, ...) can't be used as parameters.

## UFCS (Uniform Function Call Syntax)
Any value can call a function as if it were a method, with the value passed as the first argument: `value.f(rest, of, args)` is equivalent to `f(value, rest, of, args)`.

Only functions can be called this way. With `x = 3`, `5.x()` is an error rather than `5 * 3`, and the same goes for a function's parameters inside its body.

```
> f(x) = 2x

> 5.f()
= 10

> g(x, y) = x + y

> 5.g(3)
= 8

> g(x) = x + 1

> 5.f().g()
= 11
```

The lexer is careful to distinguish a decimal point from a UFCS dot, `10.5.max(3)` parses `10.5` as the number, then `.max(3)` as a method call, rather than getting confused by the second `.`:
```
> sqrt 10.5.max(3)
= 3.2403703492
```

## Statements
Several statements can share one input, separated by `;`. They run in order, so each one sees what the ones before it defined, and the answer is the last statement's.

```
> a = 2; b = a * 3; a + b
= 8

> sq(x) = x^2; cube(x) = x * sq(x); cube(3)
= 27
```

Line breaks are just whitespace, so one statement can span several lines, and only `;` ends one. A statement that is missing its `;` runs on into the next line, which usually ends in an error, but not always: `x = 2` followed by `-1` on the next line is `x = 1`. When a file does something unexpected, check the `;` at the end of each statement.

Empty statements, such as a trailing `;`, are skipped. The first error stops the statements after it, and whatever ran before it stays defined. The error points into the whole input:

```
> a = 1; b = zzz; c = 3
Resolver Error: unknown identifier 'zzz'
 a = 1; b = zzz; c = 3
            ^^^
```

Each function keeps only its own statement as its definition, so `help` shows just that statement.

## Comments
`#` starts a comment, which runs to the end of the line. A `;` inside a comment is part of it, and a statement that is only a comment is skipped.

```
# geometry.math
sq(x) = x^2;          # square
cube(x) = x * sq(x);  # uses sq; defined above
```

A comment on the same line as a statement, after its `;`, goes with that statement; comments on the lines above a statement go with it too. A function keeps its comments with its definition, so `help` shows them:

```
> help cube
cube is a user-defined function.

cube(x) = x * sq(x);  # uses sq; defined above
```

## Loading Files
`load <file>` runs the statements in a file as if they had been typed in, so whatever the file defines is there afterwards. It says what the file defined:

```
> load geometry.math
Loaded geometry.math: sq(x), dist(ax, ay, bx, by), unit

> dist(0, 0, 3, 4)
= 5
```

A load is a statement like any other, so it can share a line: `load geometry.math; dist(0, 0, 3, 4)`.

`load` takes a single file. To load several, use one `load` per file: `load a.math; load b.math`. A path with spaces in it goes in double quotes: `load "my file.math"`. A path can't contain `#` or `;`, since those start a comment or end the statement before the path is read.

A relative path typed in starts from the directory the calculator was started in. A relative path inside a loaded file starts from that file's directory, so a file can load its neighbours wherever it is loaded from. This is how `std/std.math` loads the rest of the [standard library](std.md).

If a file defines a name that already stood for something from elsewhere, the load says so, since a file quietly replacing a name is easy to miss. Loading the same file again replaces nothing, as those names were its own:

```
> sq(x) = x * x

> load geometry.math
Loaded geometry.math: sq(x), dist(ax, ay, bx, by), unit
  replaced: sq(x) (typed in)
```

The first error in a file stops the rest of it, and whatever ran before it stays defined, just as with `;`. The error is shown against the file, with where in it the failure is:

```
> load bad.math
Resolver Error: unknown identifier 'zzz'
 --> bad.math:3:5
 b = zzz + 1;
     ^^^
```

A file can't load itself, directly or through another file. `load` is reserved: it can't be the name of a variable or function, though it can still name a parameter.

## Private Names
A name that starts with `p__` is private. It works like any other name, but it isn't listed when a file is loaded or by `help`. It is meant for helpers that only the definitions around them use:

```
# geometry.math
p__norm(a, b) = sqrt(sq(a) + sq(b));  # private helper
dist(ax, ay, bx, by) = p__norm(bx - ax, by - ay);
```

`help p__norm` still describes it. A private name a file replaces is still reported, since replacing another file's helper breaks whatever used it.

## Help
`help` lists the built-in functions and constants, and the names you have defined, grouped by where they came from. Private names are left out.

```
> help
Available functions: sin, cos, tan, sqrt, abs, ln, exp, floor, ceil, round, recip, cbrt, log, rad, deg, pow, trunc, int, asin, acos, atan, atan2, sinh, cosh, tanh, clamp, gcd, lcm, max, min
Available constants: pi, e, inf, true, false, tau, phi

Your definitions:
  From geometry.math: dist(ax, ay, bx, by), sq(x), unit

Type 'help <name>' for further details.
Type 'load <file>' to run the statements in a file.
```

`help <name>` describes a built-in, a constant, `load`, or one of your functions or variables, and says which file and line a name was defined on:

```
> help dist
dist is a user-defined function.

dist(ax, ay, bx, by) = p__norm(bx - ax, by - ay)

Defined in geometry.math:4.

> help unit
unit is a variable, currently 1.

Defined in geometry.math:5.
```

## Precision
Numbers are 64-bit floating point. An answer keeps 15 significant digits, and at most 10 decimals, which trims the noise floating point leaves behind without changing the digits that are real:

```
> 0.1 + 0.2
= 0.3

> 1/3
= 0.3333333333

> 8944394323791464
= 8944394323791464
```

Whole numbers are exact up to 2^53 (about 9 × 10^15). Past that, a number is the nearest one floating point can hold, so `2^53 + 1` is `9007199254740992`.
