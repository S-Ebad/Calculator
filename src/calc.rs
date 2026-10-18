use strum::IntoEnumIterator;

use crate::constant::Constant;
use crate::errors::{
    CalcError, FileError, LoadError, LoadErrorKind, ParseError, ParseErrorKind, ResolverError,
    ResolverErrorKind, Span,
};
use crate::expr::Depth;
use crate::function::Function;
use crate::lexer::{self, Lexer};
use crate::raw_expr::{RawExpr, Statement};
use crate::scope::Scope;
use crate::user_function::UserFunction;

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

const PRECISION: f64 = 1e10;

/// The stack every line is solved on, which the limits in `Depth` are
/// measured against.
pub const STACK_SIZE: usize = 64 * 1024 * 1024;

pub type CacheKey = (String, Vec<u64>);

/// The word that starts a statement loading a file, and so a name that can't
/// be given to anything else.
const LOAD: &str = "load";

/// What a `load` statement asked for: the file as written, and where.
type LoadTarget<'a> = Result<(&'a str, Span), LoadError>;

/// A file partway through loading.
struct Loading {
    /// to recognise the same file however it was named
    canonical: PathBuf,

    /// as the user would name it, for messages and for resolving a relative
    /// path that it loads in turn
    shown: PathBuf,
}

pub struct Calculator {
    vars: HashMap<String, f64>,
    funcs: HashMap<String, UserFunction>,
    cache: HashMap<CacheKey, f64>,

    // the files being loaded, outermost first
    loading: Vec<Loading>,
}

impl Calculator {
    pub fn new() -> Self {
        Self {
            vars: HashMap::new(),
            funcs: HashMap::new(),
            cache: HashMap::new(),
            loading: Vec::new(),
        }
    }

    /// A name stands for one kind of thing. Letting it be both a variable and
    /// a function leaves one of them unreachable, since whether a name is a
    /// call is decided while the line is still being read.
    ///
    /// Replacing a name with another of its own kind is fine; only crossing
    /// from one kind to the other is refused.
    fn check_free_for(
        &self,
        taken: bool,
        kind: ResolverErrorKind,
        span: Span,
    ) -> Result<(), ResolverError> {
        if !taken {
            return Ok(());
        }

        Err(ResolverError::new(kind, Some(span)))
    }

    fn check_not_a_function(&self, name: &str, span: Span) -> Result<(), ResolverError> {
        let taken = self.funcs.contains_key(name);
        let kind = ResolverErrorKind::AlreadyAFunction(name.to_owned());

        self.check_free_for(taken, kind, span)
    }

    fn check_not_a_variable(&self, name: &str, span: Span) -> Result<(), ResolverError> {
        let taken = self.vars.contains_key(name);
        let kind = ResolverErrorKind::AlreadyAVariable(name.to_owned());

        self.check_free_for(taken, kind, span)
    }

    /// `load` starts a statement that loads a file, so a variable or function
    /// by that name could never be assigned, or in some cases even read.
    fn check_not_reserved(name: &str, span: Span) -> Result<(), ParseError> {
        if name != LOAD {
            return Ok(());
        }

        let kind = ParseErrorKind::InvalidAssignmentTarget(name.to_owned());
        let note = format!("'{}' is reserved for loading a file", LOAD);

        Err(ParseError::with_note(kind, Some(span), note))
    }

    pub fn set_variable(&mut self, name: &str, value: f64) {
        // a function body reads a global when it is called, not when it is
        // written, so a cached result may depend on this name without the key
        // saying so. only the functions that actually read it are at risk,
        // which is what keeps 'ans' from clearing the cache after every answer
        if self.funcs.values().any(|func| func.reads(name)) {
            self.cache.clear();
        }

        self.vars.insert(name.to_string(), value);
    }

    pub fn set_user_function(&mut self, function: UserFunction) {
        // not just this function's own entries: anything that called it cached
        // a result computed from the body being replaced
        self.cache.clear();

        self.funcs.insert(function.name().to_owned(), function);
    }

    fn help(&self, name: &str) {
        if name.is_empty() {
            let glob_funcs: Vec<String> = Function::iter()
                .map(|f| f.to_string().to_lowercase())
                .collect();

            let glob_const: Vec<String> = Constant::iter()
                .map(|c| c.to_string().to_lowercase())
                .collect();

            let user_funcs: Vec<&str> = self.funcs.keys().map(|k| k.as_str()).collect();

            println!("Available functions: {}", glob_funcs.join(", "));
            println!("Available constants: {}", glob_const.join(", "));

            if !user_funcs.is_empty() {
                println!(
                    "Available user-defined functions: {}",
                    user_funcs.join(", ")
                );
            }

            println!("\nType 'help <name>' for further details.");
            println!("Type 'load <file>' to run the statements in a file.");
            return;
        }

        let help_str = if name == LOAD {
            "load <file> runs the statements in a file, as if they had been typed in.\n\
             A relative path inside a loaded file starts from that file's directory.\n\
             Quote a path that has spaces in it: load \"my file.math\""
        } else if let Some(func) = Function::from(name) {
            func.help()
        } else if let Some(user_func) = self.funcs.get(name) {
            &user_func.help()
        } else if let Some(constant) = Constant::from(name) {
            constant.help()
        } else {
            &format!(
                "No help found for '{}'. Type 'help' to see available functions and constants.",
                name
            )
        };

        println!("{}", help_str);
    }

    /// What a line is asking for help with, if it is asking at all.
    ///
    /// The word has to stand on its own. Letters running straight on from it
    /// are one identifier, so 'helpme' is a name like any other rather than a
    /// request for help with 'me'.
    fn help_argument(buf: &str) -> Option<&str> {
        let line = buf.trim();
        let rest = line.strip_prefix("help")?;

        if rest.is_empty() {
            return Some(rest);
        }

        rest.starts_with(char::is_whitespace).then(|| rest.trim())
    }

    fn is_valid_help_name(s: &str) -> bool {
        s.is_empty() || s.chars().all(|c| c.is_alphabetic() || c == '_')
    }

    /// The file a statement is asking to load, if it is a load at all.
    ///
    /// `code` is the statement with its comments blanked out, so a span into
    /// it is a span into the statement. Like `help`, the word has to stand on
    /// its own; unlike `help`, whatever follows it is the file, which has to be
    /// a single one.
    fn load_target(code: &str) -> Option<LoadTarget<'_>> {
        let start = code.len() - code.trim_start().len();
        let after = start + LOAD.len();
        let rest = code[start..].strip_prefix(LOAD)?;

        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return None;
        }

        let keyword = Span::new(start, after);
        let arg = rest.trim();

        // an attempt to assign to 'load' rather than a file named '=', which
        // the parser reports as the reserved name it is
        if arg.starts_with('=') {
            return None;
        }

        if arg.is_empty() {
            let note = "usage: load <file>";
            let kind = LoadErrorKind::MissingFile;

            return Some(Err(LoadError::with_note(kind, Some(keyword), note)));
        }

        let arg_start = after + (rest.len() - rest.trim_start().len());
        let arg_end = arg_start + arg.len();

        // a quoted path may have spaces in it; an unquoted one ends at the first
        let (path, path_end, extra) = match arg.strip_prefix('"') {
            Some(quoted) => {
                let Some(len) = quoted.find('"') else {
                    let span = Span::new(arg_start, arg_end);
                    let note = "end the file name with '\"'";
                    let kind = LoadErrorKind::UnclosedQuote;

                    return Some(Err(LoadError::with_note(kind, Some(span), note)));
                };

                let path_end = arg_start + len + 2;
                (&quoted[..len], path_end, &quoted[len + 1..])
            }

            None => {
                let len = arg.find(char::is_whitespace).unwrap_or(arg.len());
                (&arg[..len], arg_start + len, &arg[len..])
            }
        };

        if !extra.trim().is_empty() {
            let extra_start = arg_end - extra.trim_start().len();
            let span = Span::new(extra_start, arg_end);
            let note = "load one file per statement: load a.math; load b.math";
            let kind = LoadErrorKind::ExtraArgument;

            return Some(Err(LoadError::with_note(kind, Some(span), note)));
        }

        if path.is_empty() {
            let kind = LoadErrorKind::MissingFile;
            let span = Span::new(arg_start, path_end);

            return Some(Err(LoadError::with_note(
                kind,
                Some(span),
                "usage: load <file>",
            )));
        }

        Some(Ok((path, Span::new(arg_start, path_end))))
    }

    /// Run the statements of a file into the current workspace.
    ///
    /// They run as if they had been typed in, so the first error stops the
    /// rest and what ran before it stays defined. A relative path is taken
    /// from the directory of the file that names it, if it is named by one.
    fn load(&mut self, path: &str, span: Span) -> Result<Option<f64>, CalcError> {
        let shown = match self.loading.last() {
            Some(parent) => parent.shown.parent().unwrap_or(Path::new("")).join(path),
            None => PathBuf::from(path),
        };

        let unreadable = |err: io::Error| {
            let kind = LoadErrorKind::Unreadable {
                path: shown.display().to_string(),
                reason: describe_io_error(&err),
            };

            LoadError::new(kind, Some(span))
        };

        let canonical = shown.canonicalize().map_err(unreadable)?;

        // a file that loads itself, directly or through another, never ends
        if self.loading.iter().any(|file| file.canonical == canonical) {
            let kind = LoadErrorKind::AlreadyLoading(shown.display().to_string());
            let note = "a file can't load itself, directly or through another file";

            return Err(LoadError::with_note(kind, Some(span), note).into());
        }

        let src = std::fs::read_to_string(&canonical).map_err(unreadable)?;

        self.loading.push(Loading {
            canonical,
            shown: shown.clone(),
        });

        let result = self.solve_statements(&src);
        self.loading.pop();

        if let Err(error) = result {
            let path = shown.display().to_string();
            return Err(FileError::new(path, src, error).into());
        }

        Ok(None)
    }

    /// Evaluate one line of input.
    ///
    /// The work runs on a thread of its own, so how deep an expression or a
    /// recursion may go is set by a stack this crate chose rather than by
    /// whatever thread the caller happens to be on. The stack is only reserved:
    /// what is actually used grows with the depth reached.
    pub fn solve(&mut self, buf: &str) -> Result<Option<f64>, CalcError> {
        std::thread::scope(|scope| {
            let worker = std::thread::Builder::new()
                .name("calc".to_string())
                .stack_size(STACK_SIZE)
                .spawn_scoped(scope, || self.solve_on_this_thread(buf))
                .expect("failed to spawn the evaluation thread");

            // a panic is a bug rather than a result, so it carries on as one
            worker
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    }

    /// Solve each statement of the input in turn, separated by ';'.
    ///
    /// Statements run in order, so a later one sees what an earlier one
    /// defined, and the result is the last statement's. The first error stops
    /// the rest; what ran before it stays done.
    fn solve_on_this_thread(&mut self, buf: &str) -> Result<Option<f64>, CalcError> {
        // an input with nothing in it at all is still a mistake
        if buf.trim().is_empty() {
            return self.solve_statement(buf, buf);
        }

        self.solve_statements(buf)
    }

    /// Solve the statements of `buf` in order, answering with the last one.
    /// Unlike a typed line, a file with nothing in it is simply empty.
    fn solve_statements(&mut self, buf: &str) -> Result<Option<f64>, CalcError> {
        let mut ans = None;

        for piece in lexer::statements(buf) {
            // a trailing ';', a doubled one, or a statement that is only a
            // comment leaves nothing to solve
            if !piece.has_code {
                continue;
            }

            // each statement is solved against its own text, so a function
            // keeps only its own definition rather than the whole input, and
            // the error is moved back to where it sits in the input
            ans = self
                .solve_statement(piece.text, piece.described)
                .map_err(|err| err.shifted(piece.offset))?;
        }

        Ok(ans)
    }

    /// Solve a single statement. `described` is the same statement with any
    /// comment that goes with it, which is what a definition keeps.
    fn solve_statement(&mut self, buf: &str, described: &str) -> Result<Option<f64>, CalcError> {
        // whitespace and comments around a statement are only what separates
        // it from the one before
        let code = lexer::blank_comments(buf);

        if let Some(rest) =
            Self::help_argument(code.trim()).filter(|rest| Self::is_valid_help_name(rest))
        {
            self.help(rest);

            return Ok(None);
        }

        if let Some(target) = Self::load_target(&code) {
            let (path, span) = target?;
            return self.load(path, span);
        }

        let lexer = Lexer::new(buf)?;
        let expr = RawExpr::parse(lexer, &self.funcs)?;
        expr.check_errors()?;

        let stmt = expr.classify(described)?;

        let ans = match stmt {
            Statement::FuncDef(user_function, head) => {
                Self::check_not_reserved(user_function.name(), head)?;
                self.check_not_a_variable(user_function.name(), head)?;
                user_function.body().check_builtin_calls()?;
                self.set_user_function(user_function);

                return Ok(None);
            }

            Statement::Assign(name, head, expr) => {
                Self::check_not_reserved(&name, head)?;
                self.check_not_a_function(&name, head)?;

                expr.check(&Scope::globals(&self.vars), &self.funcs, Depth::new())?;

                let ans = expr.eval(
                    &Scope::globals(&self.vars),
                    &self.funcs,
                    &mut self.cache,
                    Depth::new(),
                )?;
                self.set_variable(&name, ans);

                ans
            }

            Statement::Eval(expr) => {
                expr.check(&Scope::globals(&self.vars), &self.funcs, Depth::new())?;

                expr.eval(
                    &Scope::globals(&self.vars),
                    &self.funcs,
                    &mut self.cache,
                    Depth::new(),
                )?
            }
        };

        let ans = (ans * PRECISION).round() / PRECISION;
        self.set_variable("ans", ans);

        Ok(Some(ans))
    }
}

/// Why a file could not be read, in the words of the message it goes into.
fn describe_io_error(err: &io::Error) -> String {
    match err.kind() {
        io::ErrorKind::NotFound => "no such file".to_string(),
        io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        io::ErrorKind::IsADirectory => "it is a directory".to_string(),
        io::ErrorKind::InvalidData => "it is not valid UTF-8 text".to_string(),
        _ => err.to_string(),
    }
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}
