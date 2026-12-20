use std::{env, fs, hint::black_box, time::Instant};

use enzo::{Event, Session, parse};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or("usage: measure_engine SOURCE REPEATS")?;
    let repeats: u32 = args.next().ok_or("missing repeat count")?.parse()?;
    if repeats == 0 {
        return Err("repeat count must be positive".into());
    }
    let source = fs::read_to_string(path)?;

    let start = Instant::now();
    for _ in 0..repeats {
        black_box(parse(black_box(&source)));
    }
    let parse_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(repeats);

    let program = parse(&source);
    let start = Instant::now();
    for _ in 0..repeats {
        let mut failed = false;
        Session::new().execute(&program, |event| {
            failed |= matches!(event, Event::Diagnostic(_));
            black_box(event);
        });
        if failed {
            return Err("workload produced a diagnostic".into());
        }
    }
    let eval_ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(repeats);
    println!("{parse_ms:.6} {eval_ms:.6}");
    Ok(())
}
