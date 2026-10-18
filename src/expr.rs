use std::collections::HashMap;

use crate::{
    calc::CacheKey,
    errors::{EvalError, EvalErrorKind, Span},
    operator::Operator,
    raw_expr::RawExpr,
    resolver::Node,
    scope::Scope,
    user_function::UserFunction,
};

#[macro_export]
macro_rules! write_args {
    ($f:expr, $func:expr, $args:expr) => {
        write!(
            $f,
            "{}({})",
            $func,
            $args
                .iter()
                .map(|x| x.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
}

fn to_bits(args: &[f64]) -> Vec<u64> {
    args.iter().map(|x| x.to_bits()).collect()
}

/// How many tail calls one call may run through before it is taken to be an
/// infinite loop. A tail call costs no stack, so this bounds time rather than
/// depth: about a second for an ordinary body in an unoptimised build.
const MAX_TAIL_CALLS: usize = 500_000;

/// How far into a user call, and how much native stack that has cost.
///
/// `calls` bounds how deeply user functions may nest; it is the limit a
/// runaway recursion is expected to hit. `cost` approximates the stack itself,
/// which is a separate concern: a body is evaluated underneath the frames of
/// every call above it, so a modest body depth at a modest call depth still
/// overflows.
///
/// Descents are weighted because they are not alike: a level of parsing
/// carries a whole match of locals and takes more stack than a level of
/// evaluation. Counting them equally would either leave parsing unprotected or
/// refuse recursion depths that are perfectly safe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Depth {
    calls: u32,
    cost: u32,
}

impl Depth {
    // an ordinary recursive body spends a few units of cost per call, so this
    // is reached well before the cost is, and a runaway recursion reports
    // itself as one
    const MAX_CALLS: u32 = 1000;

    // measured against `calc::STACK_SIZE` in an unoptimised build, which is
    // the larger per-level cost: the worst shapes measured spend just under
    // 4 KiB a unit, so this keeps about half of the stack in reserve
    const MAX_COST: u32 = 8000;
    const NESTING_COST: u32 = 4;
    const EVAL_COST: u32 = 1;

    pub fn new() -> Self {
        Self::default()
    }

    /// One level further into a nested expression, while parsing or checking.
    pub fn nest(self) -> Self {
        Self {
            cost: self.cost + Self::NESTING_COST,
            ..self
        }
    }

    /// One level further down an expression tree, while evaluating.
    pub fn step(self) -> Self {
        Self {
            cost: self.cost + Self::EVAL_COST,
            ..self
        }
    }

    /// One level further into a user function body.
    pub fn call(self) -> Self {
        Self {
            calls: self.calls + 1,
            cost: self.cost + Self::EVAL_COST,
        }
    }

    pub fn calls_exceeded(&self) -> bool {
        self.calls >= Self::MAX_CALLS
    }

    pub fn exhausted(&self) -> bool {
        self.cost >= Self::MAX_COST
    }
}

impl RawExpr {
    /// Evaluate the expression where it is stored.
    ///
    /// Each node is resolved as it is reached rather than in a pass of its own,
    /// so a call reads its body in place: nothing is copied, a branch that is
    /// not taken is never looked at, and only one walk is ever on the stack.
    pub fn eval(
        &self,
        scope: &Scope,
        funcs: &HashMap<String, UserFunction>,
        cache: &mut HashMap<CacheKey, f64>,
        depth: Depth,
    ) -> Result<f64, EvalError> {
        // operator.rs and function.rs have no spans to offer; this is the layer
        // that knows where the expression came from, so it attaches them
        let span = self.span;
        let at_span = |kind| EvalError::new(kind, Some(span));

        if depth.calls_exceeded() {
            return Err(at_span(EvalErrorKind::RecursionLimit));
        }

        if depth.exhausted() {
            return Err(at_span(EvalErrorKind::ExpressionTooDeep));
        }

        let depth = depth.step();

        match self.resolve(scope, funcs)? {
            Node::Number(num) => Ok(num),

            Node::Binary { op, lhs, rhs } => {
                let lhs = lhs.eval(scope, funcs, cache, depth)?;
                let rhs = rhs.eval(scope, funcs, cache, depth)?;

                op.perform_op(lhs, Some(rhs)).map_err(at_span)
            }

            Node::Scaled { value, rhs } => {
                let rhs = rhs.eval(scope, funcs, cache, depth)?;

                Operator::ImplicitMul
                    .perform_op(value, Some(rhs))
                    .map_err(at_span)
            }

            Node::Unary { op, expr } => op
                .perform_op(expr.eval(scope, funcs, cache, depth)?, None)
                .map_err(at_span),

            Node::Call { func, args } => {
                let args = eval_args(args, scope, funcs, cache, depth)?;

                func.call(&args).map_err(at_span)
            }

            Node::If {
                condition,
                then,
                else_,
            } => {
                if condition.eval(scope, funcs, cache, depth)? != 0.0 {
                    then.eval(scope, funcs, cache, depth)
                } else {
                    else_.eval(scope, funcs, cache, depth)
                }
            }

            Node::UserCall { func, args } => {
                let args = eval_args(args, scope, funcs, cache, depth)?;

                call_user(func, args, span, scope, funcs, cache, depth)
            }
        }
    }
}

/// What a body comes to: a value, or the call it ends in, which is left for
/// the caller to make so that the stack does not grow with it.
enum Tail<'a> {
    Value(f64),

    Call {
        func: &'a UserFunction,
        args: Vec<f64>,
        span: Span,
    },
}

impl RawExpr {
    /// Evaluate a function body as far as its tail.
    ///
    /// The branch a '?:' takes is the body's tail when the '?:' is, so this
    /// walks down through them rather than recursing. A user call reached that
    /// way is the last thing the body does, so it is handed back instead of
    /// made. Anything else is evaluated as usual.
    fn eval_tail<'a>(
        &'a self,
        scope: &Scope,
        funcs: &'a HashMap<String, UserFunction>,
        cache: &mut HashMap<CacheKey, f64>,
        depth: Depth,
    ) -> Result<Tail<'a>, EvalError> {
        if depth.calls_exceeded() {
            return Err(EvalError::new(
                EvalErrorKind::RecursionLimit,
                Some(self.span),
            ));
        }

        let mut expr = self;

        loop {
            match expr.resolve(scope, funcs)? {
                Node::If {
                    condition,
                    then,
                    else_,
                } => {
                    let taken = condition.eval(scope, funcs, cache, depth)? != 0.0;
                    expr = if taken { then } else { else_ };
                }

                Node::UserCall { func, args } => {
                    let args = eval_args(args, scope, funcs, cache, depth)?;
                    let span = expr.span;

                    return Ok(Tail::Call { func, args, span });
                }

                _ => return expr.eval(scope, funcs, cache, depth).map(Tail::Value),
            }
        }
    }
}

/// The calls one user call has run through by way of its tail.
///
/// Only the ends are kept, since a long loop would otherwise keep one frame
/// per pass: the call that started it, the one now running, and the one whose
/// body made that call, which is the source its call site is written in.
struct TailChain<'a> {
    first: &'a UserFunction,
    first_span: Span,

    previous: Option<&'a UserFunction>,

    current: &'a UserFunction,
    current_span: Span,

    count: usize,
}

impl<'a> TailChain<'a> {
    fn new(func: &'a UserFunction, span: Span) -> Self {
        Self {
            first: func,
            first_span: span,
            previous: None,
            current: func,
            current_span: span,
            count: 0,
        }
    }

    /// Move on to the call the current body ended in.
    fn advance(&mut self, func: &'a UserFunction, span: Span) {
        self.previous = Some(self.current);
        self.current = func;
        self.current_span = span;
        self.count += 1;
    }

    /// The frames an error raised in the current body passes on its way out.
    fn explain(&self, err: EvalError, scope: &Scope) -> EvalError {
        // a name the callee could not find may be one of its caller's. that it
        // is out of reach is the deliberate rule rather than an oversight, so
        // the diagnostic should say which it is. every boundary checks its
        // own, so a name bound further up is still recognised on the way out
        let bound_by_caller = |name: &str| match self.previous {
            Some(caller) => caller.params().iter().any(|param| param == name),
            None => scope.has_param(name),
        };

        let err = match err.unresolved_name() {
            Some(unresolved) if bound_by_caller(unresolved) => {
                let note = format!(
                    "'{}' is a parameter of a calling function; pass it as an argument",
                    unresolved
                );

                err.or_note(note)
            }

            _ => err,
        };

        let current = self.current;
        let err = err.push_frame(current.name(), current.src(), self.current_span);

        let Some(previous) = self.previous else {
            return err;
        };

        // the current call is written in the previous body, so when that is
        // not the first one, what came between is all that is left out
        let err = match self.count {
            1 => err,
            count => err.push_skipped(count - 1, previous.src()),
        };

        err.push_frame(self.first.name(), self.first.src(), self.first_span)
    }
}

// the parts of a call live in functions of their own. an unoptimised build
// gives every local of a function its own slot, so kept inline they would sit
// in each frame of the walk rather than only while a call is being made

fn eval_args(
    args: &[RawExpr],
    scope: &Scope,
    funcs: &HashMap<String, UserFunction>,
    cache: &mut HashMap<CacheKey, f64>,
    depth: Depth,
) -> Result<Vec<f64>, EvalError> {
    args.iter()
        .map(|expr| expr.eval(scope, funcs, cache, depth))
        .collect()
}

/// Make a user call, along with every call its body ends in.
///
/// A call in tail position does not go one level deeper: its arguments
/// replace the current ones and the loop goes round again, so a function that
/// recurses by its tail runs in constant stack. Only the first call's result
/// is cached; every call in the chain comes to the same value, but caching
/// each of them would hold one entry per pass.
fn call_user<'a>(
    func: &'a UserFunction,
    args: Vec<f64>,
    span: Span,
    scope: &Scope,
    funcs: &'a HashMap<String, UserFunction>,
    cache: &mut HashMap<CacheKey, f64>,
    depth: Depth,
) -> Result<f64, EvalError> {
    let key = (func.name().to_owned(), to_bits(&args));

    // cache hit
    if let Some(num) = cache.get(&key) {
        return Ok(*num);
    }

    let mut chain = TailChain::new(func, span);
    let mut args = args;

    let result = loop {
        // the body's own parameters over the same globals
        let current = chain.current;
        let frame = scope.frame(current.params(), &args);

        let (next, next_args, next_span) =
            match current.body().eval_tail(&frame, funcs, cache, depth.call()) {
                Ok(Tail::Value(value)) => break value,
                Ok(Tail::Call { func, args, span }) => (func, args, span),
                Err(err) => return Err(chain.explain(err, scope)),
            };

        // a call already answered ends the chain early
        if let Some(value) = cache.get(&(next.name().to_owned(), to_bits(&next_args))) {
            break *value;
        }

        if chain.count >= MAX_TAIL_CALLS {
            let kind = EvalErrorKind::TailCallLimit(MAX_TAIL_CALLS);
            let note = "this call never reached a value".to_string();
            let err = EvalError::with_note(kind, Some(next_span), note);

            return Err(chain.explain(err, scope));
        }

        chain.advance(next, next_span);
        args = next_args;
    };

    cache.insert(key, result);

    Ok(result)
}
