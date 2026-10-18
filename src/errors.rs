use crate::{function::Function, lexer::Token, operator::Operator, raw_expr::RawExpr};

#[derive(Debug)]
pub enum CalcError {
    Lexer(Box<LexerError>),
    Parser(Box<ParseError>),
    Resolver(Box<ResolverError>),
    Eval(Box<EvalError>),
    Load(Box<LoadError>),

    /// An error raised by a statement of a loaded file. Its spans index into
    /// the file rather than the input, so it carries the file along.
    InFile(Box<FileError>),
}

impl CalcError {
    /// The same error with its spans moved `by` bytes along, for a statement
    /// that started partway into a longer input.
    ///
    /// Only the outermost layer is written in the input's terms. Below a call,
    /// spans index into the definition being run, which no offset into the
    /// input applies to.
    pub(crate) fn shifted(mut self, by: usize) -> Self {
        let shift = |span: &mut Option<Span>| {
            if let Some(span) = span {
                *span = span.shift(by);
            }
        };

        match &mut self {
            CalcError::Lexer(e) => shift(&mut e.span),
            CalcError::Parser(e) => shift(&mut e.span),
            CalcError::Resolver(e) => shift(&mut e.span),
            CalcError::Load(e) => shift(&mut e.span),

            // already written in the file's terms, which no offset into the
            // input applies to
            CalcError::InFile(_) => (),

            // frames are innermost first, so the call made from the input is
            // the last one
            CalcError::Eval(e) => match e.frames.as_deref_mut().and_then(|f| f.last_mut()) {
                Some(CallFrame::Call { call_span, .. }) => *call_span = call_span.shift(by),
                Some(CallFrame::Skipped { .. }) => (),
                None => shift(&mut e.span),
            },
        }

        self
    }

    // every variant is a Diagnostic, so reporting is pure delegation
    fn inner(&self) -> &dyn Diagnostic {
        match self {
            CalcError::Lexer(e) => e.as_ref(),
            CalcError::Parser(e) => e.as_ref(),
            CalcError::Resolver(e) => e.as_ref(),
            CalcError::Eval(e) => e.as_ref(),
            CalcError::Load(e) => e.as_ref(),
            CalcError::InFile(e) => e.as_ref(),
        }
    }
}

impl Diagnostic for CalcError {
    fn span(&self) -> &Option<Span> {
        self.inner().span()
    }

    fn message(&self) -> String {
        self.inner().message()
    }

    fn note(&self) -> &Option<String> {
        self.inner().note()
    }

    fn prefix(&self) -> &'static str {
        self.inner().prefix()
    }

    fn frames(&self) -> &[CallFrame] {
        self.inner().frames()
    }

    fn file(&self) -> Option<(&str, &str)> {
        self.inner().file()
    }
}

impl From<LexerError> for CalcError {
    fn from(value: LexerError) -> Self {
        Self::Lexer(Box::new(value))
    }
}

impl From<ParseError> for CalcError {
    fn from(value: ParseError) -> Self {
        Self::Parser(Box::new(value))
    }
}

impl From<ResolverError> for CalcError {
    fn from(value: ResolverError) -> Self {
        Self::Resolver(Box::new(value))
    }
}

impl From<EvalError> for CalcError {
    fn from(value: EvalError) -> Self {
        Self::Eval(Box::new(value))
    }
}

impl From<LoadError> for CalcError {
    fn from(value: LoadError) -> Self {
        Self::Load(Box::new(value))
    }
}

impl From<FileError> for CalcError {
    fn from(value: FileError) -> Self {
        Self::InFile(Box::new(value))
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn merge(self, b: Self) -> Self {
        let start = self.start.min(b.start);
        let end = self.end.max(b.end);

        Self { start, end }
    }

    fn shift(self, by: usize) -> Self {
        Self {
            start: self.start + by,
            end: self.end + by,
        }
    }
}

trait Diagnostic {
    fn span(&self) -> &Option<Span>;
    fn message(&self) -> String;
    fn note(&self) -> &Option<String> {
        &None
    }
    fn prefix(&self) -> &'static str {
        "Error"
    }

    /// Calls the error was raised underneath, innermost first. Only evaluation
    /// can cross into another source, so every other stage reports none.
    fn frames(&self) -> &[CallFrame] {
        &[]
    }

    /// The file the error was raised in, as its path and its text, when it
    /// was not the input itself. Spans and frames index into that text.
    fn file(&self) -> Option<(&str, &str)> {
        None
    }
}

/// One user-function call on the way to an error.
///
/// `call_span` indexes the *caller's* source, while `src` is the callee's own
/// definition line. Chaining those is what lets a diagnostic walk from the
/// line that was typed down into the body that actually failed: the outermost
/// call is rendered against the input, and each one after it against the
/// previous frame's `src`.
#[derive(Debug)]
pub enum CallFrame {
    Call {
        name: String,
        src: String,
        call_span: Span,
    },

    /// Tail calls that left no frame behind. The call after them was written
    /// in `src`, the definition of the last one skipped.
    Skipped { count: usize, src: String },
}

#[derive(Debug)]
pub enum LexerErrorKind {
    InvalidToken(char),
    InvalidNumber(String),
}

impl LexerErrorKind {
    pub fn message(&self) -> String {
        match self {
            LexerErrorKind::InvalidToken(c) => format!("invalid token {}", c),
            LexerErrorKind::InvalidNumber(num) => format!("invalid number: '{}'", num),
        }
    }
}

#[derive(Debug)]
pub struct LexerError {
    kind: LexerErrorKind,
    span: Option<Span>,
    note: Option<String>,
}

impl LexerError {
    pub fn new(kind: LexerErrorKind, span: Option<Span>) -> Self {
        Self {
            kind,
            span,
            note: None,
        }
    }

    pub fn with_note(kind: LexerErrorKind, span: Option<Span>, note: &str) -> Self {
        Self {
            kind,
            span,
            note: Some(note.to_owned()),
        }
    }

    pub fn kind(&self) -> &LexerErrorKind {
        &self.kind
    }
}

impl Diagnostic for LexerError {
    fn span(&self) -> &Option<Span> {
        &self.span
    }

    fn message(&self) -> String {
        self.kind.message()
    }

    fn note(&self) -> &Option<String> {
        &self.note
    }

    fn prefix(&self) -> &'static str {
        "Lexer Error"
    }
}

#[derive(Debug)]
pub enum ParseErrorKind {
    EmptyExpression,
    ExtraClosingParenthesis,
    MissingClosingParenthesis,
    UnexpectedEndOfInput,
    MissingOperator,
    InvalidParameter(RawExpr),
    ExpectedMethodName(Option<Token>),
    ExpectedColonAfterQuestionMark,
    TrailingComma,
    ExpectedClosingParenthesis(Token),
    InvalidAssignmentTarget(String),
    CannotStartExpression(Token),
    UnexpectedToken(Token),
    FunctionUsedAsValue(String),
    NotAFunction(String),
    DuplicateParameter(String),
    ExpressionTooDeep,
}

impl ParseErrorKind {
    pub fn message(&self) -> String {
        match self {
            ParseErrorKind::EmptyExpression => "no expression to parse".to_string(),
            ParseErrorKind::ExpressionTooDeep => "expression is nested too deeply".to_string(),
            ParseErrorKind::ExtraClosingParenthesis => {
                "unexpected closing parenthesis ')'".to_string()
            }

            ParseErrorKind::UnexpectedToken(token) => format!("unexpected token: {}", token.kind),
            ParseErrorKind::FunctionUsedAsValue(name) => {
                format!("'{}' is a function, not a value", name)
            }
            ParseErrorKind::NotAFunction(name) => format!("'{}' is a value, not a function", name),
            ParseErrorKind::DuplicateParameter(name) => {
                format!("duplicate parameter '{}'", name)
            }

            ParseErrorKind::MissingClosingParenthesis => "unclosed parenthesis".to_string(),
            ParseErrorKind::UnexpectedEndOfInput => "unexpected end of input".to_string(),
            ParseErrorKind::CannotStartExpression(token) => {
                format!("'{}' cannot start an expression", token.kind)
            }

            ParseErrorKind::MissingOperator => "missing operator between expressions".to_string(),

            ParseErrorKind::ExpectedMethodName(token) => match token {
                Some(token) => format!("expected method name after '.', got '{}'", token.kind),
                None => "expected method name after '.', got nothing".to_string(),
            },

            ParseErrorKind::ExpectedColonAfterQuestionMark => "expected ':' after '?'".to_string(),
            ParseErrorKind::TrailingComma => "trailing comma before ')'".to_string(),
            ParseErrorKind::InvalidAssignmentTarget(name) => {
                format!("cannot assign to '{}'", name)
            }
            ParseErrorKind::InvalidParameter(raw_expr) => format!(
                "function parameter must be an identifier, got '{}'",
                raw_expr.kind
            ),
            ParseErrorKind::ExpectedClosingParenthesis(token) => {
                format!("expected closing parenthesis, got '{}'", token.kind)
            }
        }
    }
}

#[derive(Debug)]
pub struct ParseError {
    kind: ParseErrorKind,
    span: Option<Span>,
    note: Option<String>,
}

impl ParseError {
    pub fn new(kind: ParseErrorKind, span: Option<Span>) -> Self {
        Self {
            kind,
            span,
            note: None,
        }
    }

    pub fn with_note(kind: ParseErrorKind, span: Option<Span>, note: String) -> Self {
        Self {
            kind,
            span,
            note: Some(note),
        }
    }

    pub fn kind(&self) -> &ParseErrorKind {
        &self.kind
    }
}

impl Diagnostic for ParseError {
    fn span(&self) -> &Option<Span> {
        &self.span
    }

    fn message(&self) -> String {
        self.kind.message()
    }

    fn note(&self) -> &Option<String> {
        &self.note
    }

    fn prefix(&self) -> &'static str {
        "Parse Error"
    }
}

#[derive(Debug)]
pub enum ResolverErrorKind {
    InvalidMultiplication {
        target: String,
        args: Vec<RawExpr>,
    },

    UnknownFunction(String),
    NotAFunction(String),
    AlreadyAFunction(String),
    AlreadyAVariable(String),
    UnknownIdentifier(String),
    BuiltinArity {
        func: Function,
        got: usize,
    },
    UndefinedAns, // when 'ans' is used as the first expression (no previous answer)
    ExpressionTooDeep,
    UnboundParameter(String),
    ArityMismatch {
        name: String,
        expected: usize,
        got: usize,
    },
}

impl ResolverErrorKind {
    pub fn message(&self) -> String {
        match self {
            ResolverErrorKind::InvalidMultiplication { target, args } => {
                format!(
                    "cannot multiply {} by multiple expressions ({})",
                    target,
                    join_args(args)
                )
            }
            ResolverErrorKind::UnknownFunction(name) => format!("unknown function '{}'", name),
            ResolverErrorKind::NotAFunction(name) => {
                format!("'{}' is a value, not a function", name)
            }
            ResolverErrorKind::AlreadyAFunction(name) => {
                format!("'{}' is already a function", name)
            }
            ResolverErrorKind::AlreadyAVariable(name) => {
                format!("'{}' is already a variable", name)
            }
            ResolverErrorKind::BuiltinArity { func, got } => format!(
                "function {} takes {} argument(s) but got {}",
                func,
                func.arity_str(),
                got
            ),
            ResolverErrorKind::ArityMismatch {
                name,
                expected,
                got,
            } => format!(
                "function {} takes {} argument(s) but got {}",
                name, expected, got
            ),
            ResolverErrorKind::UnknownIdentifier(name) => format!("unknown identifier '{}'", name),
            ResolverErrorKind::UndefinedAns => "ans not yet defined".to_string(),
            ResolverErrorKind::ExpressionTooDeep => "expression is nested too deeply".to_string(),
            ResolverErrorKind::UnboundParameter(name) => {
                format!("parameter '{}' is not bound here", name)
            }
        }
    }
}

#[derive(Debug)]
pub struct ResolverError {
    kind: ResolverErrorKind,
    span: Option<Span>,
    note: Option<String>,
}

impl ResolverError {
    pub fn new(kind: ResolverErrorKind, span: Option<Span>) -> Self {
        Self {
            kind,
            span,
            note: None,
        }
    }

    pub fn with_note(kind: ResolverErrorKind, span: Option<Span>, note: String) -> Self {
        Self {
            kind,
            span,
            note: Some(note),
        }
    }

    pub fn kind(&self) -> &ResolverErrorKind {
        &self.kind
    }
}

impl Diagnostic for ResolverError {
    fn span(&self) -> &Option<Span> {
        &self.span
    }

    fn message(&self) -> String {
        self.kind.message()
    }

    fn note(&self) -> &Option<String> {
        &self.note
    }

    fn prefix(&self) -> &'static str {
        "Resolver Error"
    }
}

#[derive(Debug)]
pub enum LoadErrorKind {
    MissingFile,
    ExtraArgument,
    UnclosedQuote,
    Unreadable { path: String, reason: String },
    AlreadyLoading(String),
}

impl LoadErrorKind {
    pub fn message(&self) -> String {
        match self {
            LoadErrorKind::MissingFile => "expected a file to load".to_string(),
            LoadErrorKind::ExtraArgument => "load takes a single file".to_string(),
            LoadErrorKind::UnclosedQuote => "unclosed quote in file name".to_string(),
            LoadErrorKind::Unreadable { path, reason } => {
                format!("cannot read '{}': {}", path, reason)
            }
            LoadErrorKind::AlreadyLoading(path) => format!("'{}' is already being loaded", path),
        }
    }
}

#[derive(Debug)]
pub struct LoadError {
    kind: LoadErrorKind,
    span: Option<Span>,
    note: Option<String>,
}

impl LoadError {
    pub fn new(kind: LoadErrorKind, span: Option<Span>) -> Self {
        Self {
            kind,
            span,
            note: None,
        }
    }

    pub fn with_note(kind: LoadErrorKind, span: Option<Span>, note: &str) -> Self {
        Self {
            kind,
            span,
            note: Some(note.to_owned()),
        }
    }

    pub fn kind(&self) -> &LoadErrorKind {
        &self.kind
    }
}

impl Diagnostic for LoadError {
    fn span(&self) -> &Option<Span> {
        &self.span
    }

    fn message(&self) -> String {
        self.kind.message()
    }

    fn note(&self) -> &Option<String> {
        &self.note
    }

    fn prefix(&self) -> &'static str {
        "Load Error"
    }
}

/// An error from a statement of a loaded file, along with the file itself.
#[derive(Debug)]
pub struct FileError {
    path: String,
    src: String,
    error: CalcError,
}

impl FileError {
    pub fn new(path: String, src: String, error: CalcError) -> Self {
        Self { path, src, error }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    /// The error as the file's statement raised it.
    pub fn error(&self) -> &CalcError {
        &self.error
    }
}

impl Diagnostic for FileError {
    fn span(&self) -> &Option<Span> {
        self.error.span()
    }

    fn message(&self) -> String {
        self.error.message()
    }

    fn note(&self) -> &Option<String> {
        self.error.note()
    }

    fn prefix(&self) -> &'static str {
        self.error.prefix()
    }

    fn frames(&self) -> &[CallFrame] {
        self.error.frames()
    }

    // a file that failed while loading another hands on the innermost one,
    // since that is where the spans point
    fn file(&self) -> Option<(&str, &str)> {
        self.error.file().or(Some((&self.path, &self.src)))
    }
}

fn join_args(args: &[RawExpr]) -> String {
    args.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug)]
pub enum EvalErrorKind {
    // resolving a user function body is a genuine eval-time step under dynamic
    // scoping, so a resolution failure is one way evaluation can fail.
    // boxed: ResolverErrorKind's widest variant carries a Vec<RawExpr>, and
    // EvalError travels up a recursive eval stack (see 04911b4)
    Resolution(Box<ResolverErrorKind>),
    RecursionLimit,
    TailCallLimit(usize),
    ExpressionTooDeep,

    DivisionByZero { lhs: f64, rhs: f64 },

    // 0 ^ -n, from both the '^' operator and pow()
    ZeroToNegativePower { base: f64, exp: f64 },

    NotPrefixOrPostfix(Operator),
    AssignmentNotAtTopLevel,

    FactorialUndefined(f64),
    FactorialTooLarge(f64),

    BuiltinArity { func: Function, got: usize },

    ClampRange { min: f64, max: f64 },

    TanAsymptote(f64),
    RecipZero,
    SqrtZeroRoot(f64),

    // the operation is defined but produced NaN
    UndefinedBinary { lhs: f64, op: Operator, rhs: f64 },

    UndefinedCall { func: Function, args: Vec<f64> },
}

impl EvalErrorKind {
    pub fn message(&self) -> String {
        match self {
            EvalErrorKind::Resolution(kind) => kind.message(),
            EvalErrorKind::RecursionLimit => "recursion limit has been reached".to_string(),
            EvalErrorKind::TailCallLimit(count) => {
                format!("possible infinite loop: gave up after {} calls", count)
            }
            EvalErrorKind::ExpressionTooDeep => "expression is nested too deeply".to_string(),

            EvalErrorKind::DivisionByZero { lhs, rhs } => {
                format!("{}/{} is undefined (division by zero)", lhs, rhs)
            }

            EvalErrorKind::ZeroToNegativePower { base, exp } => format!(
                "{0}^{1} is undefined (division by zero: 1/{0}^{2})",
                base,
                exp,
                exp.abs()
            ),

            EvalErrorKind::NotPrefixOrPostfix(op) => {
                format!("{} is not a postfix/prefix operator", op)
            }

            EvalErrorKind::AssignmentNotAtTopLevel => {
                "'=' can only be used at the top level for assignment".to_string()
            }

            EvalErrorKind::FactorialUndefined(n) => {
                format!("factorial is undefined for {}", n)
            }

            EvalErrorKind::FactorialTooLarge(n) => {
                format!("{}! is too large (max is 170!)", n)
            }

            EvalErrorKind::BuiltinArity { func, got } => format!(
                "function {} takes {} argument(s) but got {}",
                func,
                func.arity_str(),
                got
            ),

            EvalErrorKind::ClampRange { min, max } => {
                format!("clamp range min ({}) must be less than max ({})", min, max)
            }

            EvalErrorKind::TanAsymptote(n) => format!(
                "function tan({}) is undefined at asymptote (pi / 2 + n * pi)",
                n
            ),

            EvalErrorKind::RecipZero => "recip(0) is undefined (division by zero)".to_string(),

            EvalErrorKind::SqrtZeroRoot(x) => format!(
                "sqrt({0}, 0) is undefined (division by zero: {0} ^ (1/0))",
                x
            ),

            EvalErrorKind::UndefinedBinary { lhs, op, rhs } => {
                format!("{} {} {} is undefined", lhs, op, rhs)
            }

            EvalErrorKind::UndefinedCall { func, args } => format!(
                "{}({}) is undefined",
                func,
                args.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<String>>()
                    .join(", ")
            ),
        }
    }
}

#[derive(Debug)]
pub struct EvalError {
    kind: EvalErrorKind,
    span: Option<Span>,
    note: Option<String>,

    // boxed, and absent until a call boundary is crossed: EvalError rides a
    // recursive eval stack, so the no-frames case must stay cheap (see 04911b4).
    // a bare Vec would be correct but 16 bytes wider on every eval frame
    #[allow(clippy::box_collection)]
    frames: Option<Box<Vec<CallFrame>>>,
}

impl EvalError {
    pub fn new(kind: EvalErrorKind, span: Option<Span>) -> Self {
        Self {
            kind,
            span,
            note: None,
            frames: None,
        }
    }

    pub fn with_note(kind: EvalErrorKind, span: Option<Span>, note: String) -> Self {
        Self {
            kind,
            span,
            note: Some(note),
            frames: None,
        }
    }

    pub fn kind(&self) -> &EvalErrorKind {
        &self.kind
    }

    /// Record that this error happened underneath a call to `name`.
    ///
    /// `self.span` keeps pointing into the body that actually failed; the frame
    /// supplies the text that span belongs to, plus where the call was written
    /// in the caller. Every boundary on the way out pushes one, which is what
    /// builds the call stack.
    /// The name a failed identifier lookup was after, if that is what this is.
    pub fn unresolved_name(&self) -> Option<&str> {
        let EvalErrorKind::Resolution(kind) = &self.kind else {
            return None;
        };

        match kind.as_ref() {
            ResolverErrorKind::UnknownIdentifier(name) => Some(name),
            _ => None,
        }
    }

    /// Add a note, leaving any the error already carries in place.
    pub fn or_note(mut self, note: String) -> Self {
        self.note.get_or_insert(note);
        self
    }

    pub fn push_frame(mut self, name: &str, src: &str, call_span: Span) -> Self {
        self.frames
            .get_or_insert_with(Default::default)
            .push(CallFrame::Call {
                name: name.to_owned(),
                src: src.to_owned(),
                call_span,
            });

        self
    }

    /// Record that `count` tail calls were made between the frame pushed
    /// before this and the one pushed after, the last of them into the
    /// function defined by `src`.
    pub fn push_skipped(mut self, count: usize, src: &str) -> Self {
        self.frames
            .get_or_insert_with(Default::default)
            .push(CallFrame::Skipped {
                count,
                src: src.to_owned(),
            });

        self
    }
}

impl Diagnostic for EvalError {
    fn span(&self) -> &Option<Span> {
        &self.span
    }

    fn message(&self) -> String {
        self.kind.message()
    }

    fn note(&self) -> &Option<String> {
        &self.note
    }

    fn prefix(&self) -> &'static str {
        match &self.kind {
            // the prefix names what went wrong, not when it was noticed
            EvalErrorKind::Resolution(_) => "Resolver Error",
            _ => "Eval Error",
        }
    }

    fn frames(&self) -> &[CallFrame] {
        self.frames.as_deref().map(Vec::as_slice).unwrap_or(&[])
    }
}

impl From<ResolverError> for EvalError {
    fn from(value: ResolverError) -> Self {
        let ResolverError { kind, span, note } = value;

        Self {
            kind: EvalErrorKind::Resolution(Box::new(kind)),
            span,
            note,
            frames: None,
        }
    }
}

// a deep recursion failure can stack ~100 frames; show the ends and count the
// rest rather than flooding the terminal
const MAX_SHOWN_FRAMES: usize = 8;
const HEAD_FRAMES: usize = 3;
const TAIL_FRAMES: usize = 3;

/// Underline `span` within its line of `src`, labelled with `label`.
///
/// A span is only meaningful against the source it was taken from, so one that
/// doesn't fit is dropped rather than used to slice (and panic).
fn underline(src: &str, span: Option<Span>, label: &str) -> Option<String> {
    let span = span?;

    let fits = span.start <= span.end
        && span.end <= src.len()
        && src.is_char_boundary(span.start)
        && src.is_char_boundary(span.end);

    if !fits {
        return None;
    }

    let line_start = src[..span.start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = src[span.end..]
        .find('\n')
        .map(|i| span.end + i)
        .unwrap_or(src.len());

    let line = &src[line_start..line_end];

    // char counts, not byte offsets, so a multi-byte char earlier in the line
    // doesn't shift the carets
    let col_start = src[line_start..span.start].chars().count();
    let col_end = src[line_start..span.end].chars().count();

    let indent = " ".repeat(col_start);
    let carets = "^".repeat((col_end - col_start).max(1));

    let label = if label.is_empty() {
        String::new()
    } else {
        format!(" {label}")
    };

    Some(format!(" {line}\n {indent}{carets}{label}"))
}

#[allow(private_bounds)]
pub fn render_error(src: &str, err: impl Diagnostic) -> String {
    let prefix = err.prefix();
    let message = err.message();
    let note = err.note().as_deref();
    let frames = err.frames();

    // an error from a loaded file is shown against that file, and says where
    // in it the failure is
    let (src, location) = match err.file() {
        Some((path, text)) => (text, Some(locate(path, text, *err.span()))),
        None => (src, None),
    };

    // Each call is written in its caller's source: the outermost against the
    // input that was typed, every one after it against the previous callee's
    // definition. Frames arrive innermost-first, so walk them in reverse.
    let mut caller = src;
    let mut blocks: Vec<String> = Vec::new();

    for frame in frames.iter().rev() {
        match frame {
            CallFrame::Call {
                name,
                src,
                call_span,
            } => {
                let label = format!("in the body of '{}'", name);

                blocks.extend(underline(caller, Some(*call_span), &label));
                caller = src;
            }

            CallFrame::Skipped { count, src } => {
                blocks.push(format!(" ... {count} tail call(s) ..."));
                caller = src;
            }
        }
    }

    // the failure itself, in whichever source the innermost frame left us in.
    // with frames above it the carets need to say what they are marking; on
    // their own the header has already said it, so only a note adds anything
    let label = match (blocks.is_empty(), note) {
        (true, Some(note)) => note.to_string(),
        (true, None) => String::new(),
        (false, Some(note)) => format!("{message} ({note})"),
        (false, None) => message.clone(),
    };

    blocks.extend(underline(caller, *err.span(), &label));

    if blocks.len() > MAX_SHOWN_FRAMES {
        let hidden = blocks.len() - HEAD_FRAMES - TAIL_FRAMES;

        let tail = blocks.split_off(blocks.len() - TAIL_FRAMES);
        blocks.truncate(HEAD_FRAMES);

        blocks.push(format!(" ... {hidden} more call(s) ..."));
        blocks.extend(tail);
    }

    blocks.splice(0..0, location);

    if blocks.is_empty() {
        return format!("{prefix}: {message}");
    }

    format!("{prefix}: {message}\n{}", blocks.join("\n"))
}

/// Where a span sits in a file, as ` --> path:line:column`, both counted from
/// one. Without a span that fits, only the path is known.
fn locate(path: &str, src: &str, span: Option<Span>) -> String {
    let start = span
        .map(|span| span.start)
        .filter(|&start| start <= src.len() && src.is_char_boundary(start));

    let Some(start) = start else {
        return format!(" --> {path}");
    };

    let before = &src[..start];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let column = src[line_start..start].chars().count() + 1;

    format!(" --> {path}:{line}:{column}")
}
