#![forbid(unsafe_code)]

use std::{
    collections::HashSet,
    env, fs,
    io::{self, BufRead, IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use enzo::{Diagnostic, DiagnosticExcerpt, Event, Session, file_includes, parse};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("enzo: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(file) = args.next() else {
        return repl();
    };
    if file == "--help" || file == "-h" {
        println!("Usage: enzo [file.enzo]");
        return Ok(());
    }
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected one .enzo file",
        ));
    }
    let mut source = String::new();
    let file = Path::new(&file).canonicalize()?;
    expand_file(&file, &mut HashSet::new(), &mut source, 0)?;
    let mut output = io::stdout().lock();
    execute(&source, &mut Session::new(), &mut output)
}

fn expand_file(
    path: &Path,
    included: &mut HashSet<PathBuf>,
    output: &mut String,
    depth: usize,
) -> io::Result<()> {
    let source = fs::read_to_string(path)?;
    included.insert(path.to_owned());
    let mut start = 0;
    for (span, name) in file_includes(&source) {
        output.push_str(&source[start..span.start]);
        let relative = path.with_file_name(name);
        match relative.canonicalize() {
            Ok(path) if included.contains(&path) => (),
            Ok(path) if depth < 64 && path.is_file() => {
                let before = output.len();
                if expand_file(&path, included, output, depth + 1).is_err() {
                    output.truncate(before);
                    output.push_str(&source[span.start..span.end]);
                }
            }
            _ => output.push_str(&source[span.start..span.end]),
        }
        start = span.end;
    }
    output.push_str(&source[start..]);
    Ok(())
}

fn execute(source: &str, session: &mut Session, output: &mut impl Write) -> io::Result<()> {
    render(source, &parse(source), session, output)
}

fn render(
    source: &str,
    program: &enzo::Program,
    session: &mut Session,
    output: &mut impl Write,
) -> io::Result<()> {
    session.try_execute(program, |event| match event {
        Event::Value(value) | Event::Output(value) => writeln!(output, "{value}"),
        Event::Title(title) => writeln!(output, "{title}"),
        Event::Diagnostic(error) => diagnostic(source, &error, output),
    })
}

fn diagnostic(source: &str, error: &Diagnostic, output: &mut impl Write) -> io::Result<()> {
    writeln!(output, "error: {}", error.message)?;
    let start = source[..error.context.start.min(source.len())]
        .rfind('\n')
        .map_or(0, |i| i + 1);
    let end = error.context.end.min(source.len());
    let end = end + source[end..].find('\n').unwrap_or(source.len() - end);
    let single_line = matches!(
        error.excerpt,
        DiagnosticExcerpt::Line | DiagnosticExcerpt::CodeLine
    );
    let code_only = matches!(
        error.excerpt,
        DiagnosticExcerpt::CodeLine | DiagnosticExcerpt::CodeStatement
    );
    for line in source[start..end].trim().lines() {
        let line = if code_only {
            line.split_once("//").map_or(line, |(code, _)| code)
        } else {
            line
        };
        if line.trim_start().starts_with("//=") {
            break;
        }
        if !line.trim().is_empty() {
            writeln!(output, "\t{}", line.trim())?;
        }
        if single_line {
            break;
        }
    }
    Ok(())
}

fn repl() -> io::Result<()> {
    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    let mut input = stdin.lock();
    let mut output = io::stdout().lock();
    let mut source = String::new();
    let mut session = Session::new();
    loop {
        if interactive {
            write!(
                output,
                "{}",
                if source.is_empty() {
                    "enzo> "
                } else {
                    "  ... "
                }
            )?;
            output.flush()?;
        }
        if input.read_line(&mut source)? == 0 {
            if !source.is_empty() {
                execute(&source, &mut session, &mut output)?;
            }
            return Ok(());
        }
        let program = parse(&source);
        if !program.needs_more_input() {
            render(&source, &program, &mut session, &mut output)?;
            source.clear();
        }
    }
}
