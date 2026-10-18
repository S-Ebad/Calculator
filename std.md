# Standard Library

`std/` is a library of functions written in the calculator's own language. Load all of it from the root of the repository with:

```
> load std/std.math
```

`std/std.math` only loads the other files, so any one of them can also be loaded on its own, such as `load std/primes.math`. From another directory, give the path to `std/std.math` from there; the files it loads are found next to it either way.

Every function here is checked against independently computed values, edge cases included.

## numbers.math

| Function | Description |
|----------|-------------|
| `mod(a, b)` | Remainder with the sign of `b`, so `mod(-7, 3)` is `2`, where `-7 % 3` is `-1` |
| `isEven(x)` | `1` if `x` is even, else `0` |
| `isOdd(x)` | `1` if `x` is odd, else `0` |
| `frac(x)` | Fractional part, keeping the sign: `frac(-2.75)` is `-0.75` |
| `roundTo(x, n)` | `x` rounded to `n` decimals; a negative `n` rounds left of the point, so `roundTo(1234.5, -2)` is `1200` |
| `snap(x, step)` | `x` rounded to the nearest multiple of `step`; a `step` of 0 leaves `x` as it is |
| `digits(x)` | Number of digits in the integer part, ignoring the sign; `1` for anything below 1 |
| `digitSum(x)` | Sum of the digits of the integer part, ignoring the sign |

## combinatorics.math

| Function | Description |
|----------|-------------|
| `choose(n, k)` | Ways to pick `k` of `n`, order ignored; `0` when `k` is negative or more than `n` |
| `perm(n, k)` | Ways to arrange `k` of `n`, order mattering; `0` when `k` is negative or more than `n` |
| `fib(n)` | The `n`th Fibonacci number, `fib(0)` being `0`; exact up to `fib(78)` |

`choose` works without factorials, so it stays exact far past `170!`: `choose(50, 25)` is `126410606437752`. A result too large for a double, such as `choose(1100, 550)` or `fib(1500)`, is `inf`.

## primes.math

| Function | Description |
|----------|-------------|
| `isPrime(x)` | `1` if `x` is prime, else `0`; a negative number or a fraction is not prime |
| `nthPrime(n)` | The `n`th prime, counting from 1: `nthPrime(1)` is `2`; `0` for `n` below 1 |
| `nextPrime(x)` | The smallest prime greater than `x` |
| `prevPrime(x)` | The largest prime less than `x`, or `0` if there is none |
| `totient(n)` | How many of 1 to `n` share no factor with `n` (Euler's totient) |

`isPrime` tries divisors up to the square root, two per call, so it reaches numbers up to about 8 × 10^12. Past that it runs into the [loop limit](features.md#recursion-and-loops) and reports a possible infinite loop. `nthPrime` checks every candidate in turn, so it slows as `n` grows: `nthPrime(5000)` takes over a second in a debug build.

## interp.math

| Function | Description |
|----------|-------------|
| `lerp(a, b, t)` | The point `t` of the way from `a` to `b`: `t = 0` gives `a`, `t = 1` gives `b` |
| `invlerp(a, b, x)` | Where `x` sits between `a` and `b`, as 0 to 1; `0` when `a` and `b` are equal |
| `remap(x, a, b, c, d)` | `x` mapped from the range `a..b` to the range `c..d` |
| `inRange(x, a, b)` | `1` if `x` is between `a` and `b` inclusive, with the bounds in either order |

## logic.math

Each of these gives `1` or `0`, and treats any nonzero number as true.

| Function | Description |
|----------|-------------|
| `not(x)` | `1` if `x` is false |
| `and(a, b)` | `1` if both are true |
| `or(a, b)` | `1` if either is true |
| `xor(a, b)` | `1` if exactly one is true |

There is no prefix `!` for "not", since `!` is the factorial.

## trig.math

| Function | Description |
|----------|-------------|
| `sec(x)`, `csc(x)`, `cot(x)` | Secant, cosecant and cotangent, in radians |
| `asinh(x)` | Inverse hyperbolic sine |
| `acosh(x)` | Inverse hyperbolic cosine, for `x` of at least 1 |
| `atanh(x)` | Inverse hyperbolic tangent, for `x` strictly between -1 and 1 |
| `sind(x)`, `cosd(x)`, `tand(x)` | Sine, cosine and tangent of `x` in degrees |

`sind`, `cosd` and `tand` are exactly 0 where they should be, so `sind(180)` is `0` rather than a tiny leftover of floating point. `asinh` and `acosh` are worked out so that a large argument can't overflow on its way to a small answer: `asinh(1e200)` is about `461.2`.

An input outside a function's range is an error rather than `NaN` or `inf`: `acosh(0.5)`, `atanh(1)`, `tand(90)` and `csc(0)` all report what went wrong.

## everyday.math

| Function | Description |
|----------|-------------|
| `percent(x, p)` | `p` percent of `x` |
| `pctChange(a, b)` | Percent change from `a` to `b`; `0` when `a` is 0 |
| `hypot(x, y)` | `sqrt(x^2 + y^2)`, without overflowing for large `x` or `y` |
| `dist(ax, ay, bx, by)` | Distance between the points `(ax, ay)` and `(bx, by)` |
| `cToF(x)`, `fToC(x)` | Celsius to Fahrenheit, and back |

## Writing a Library

The files in `std/` follow a few conventions worth copying:

- **End every statement with `;`.** A line break doesn't end a statement, so one that is missing its `;` runs on into the next line.
- **Put a comment after a definition, on the same line.** It stays with the definition, so `help` shows it.
- **Loop with tail calls.** Carry the running result as an extra parameter, so the recursive call is the last thing the function does and isn't bound by the recursion limit. See [Recursion and Loops](features.md#recursion-and-loops).
- **Keep helpers private.** Give a helper that carries those extra parameters a name starting with `p__`, so it isn't listed when the file is loaded:

```
p__fib(n, a, b) = n <= 0 ? a : p__fib(n - 1, b, a + b);
fib(n) = p__fib(n, 0, 1); # nth Fibonacci, fib(0) = 0, exact up to fib(78)
```

- **Load neighbours by relative path.** A path inside a loaded file starts from that file's directory, so a file that loads the others, like `std/std.math`, works from wherever it is loaded.
