mod days;
#[cfg(feature = "viz")]
mod draw;
mod utils;

use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "\
Advent of Code 2026

Usage:
  cargo run --release -- <day> [-p 1|2] [-e]   run one day (both parts by default)
  cargo run --release -- all [-e]              run every day that has input
  cargo run --release --features viz -- viz <day>
                                               render src/days/dayNN/viz.gif

Options:
  -p 1|2   run only that part
  -e       use src/days/dayNN/example.txt instead of inputs/dayNN.txt
  -h       show this help";

#[derive(Debug)]
enum Command {
    Run { day: u8, part: Option<u8>, example: bool },
    All { example: bool },
    Viz { day: u8 },
    Help,
}

fn parse_day(s: Option<&String>) -> Result<u8, String> {
    let s = s.ok_or("missing day number")?;
    match s.parse::<u8>() {
        Ok(d) if (1..=days::DAY_COUNT).contains(&d) => Ok(d),
        _ => Err(format!("day must be 1 to {}, got '{s}'", days::DAY_COUNT)),
    }
}

/// `args` excludes the program name.
fn parse_args(args: &[String]) -> Result<Command, String> {
    let Some(first) = args.first() else {
        return Ok(Command::Help);
    };
    match first.as_str() {
        "-h" | "--help" => return Ok(Command::Help),
        "viz" => {
            let day = parse_day(args.get(1))?;
            if let Some(extra) = args.get(2) {
                return Err(format!("unexpected argument '{extra}'"));
            }
            return Ok(Command::Viz { day });
        }
        _ => {}
    }

    let all = first == "all";
    let day = if all { 0 } else { parse_day(Some(first))? };
    let mut part = None;
    let mut example = false;
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-e" => example = true,
            "-p" if !all => match rest.next().map(String::as_str) {
                Some("1") => part = Some(1),
                Some("2") => part = Some(2),
                _ => return Err("-p needs 1 or 2".into()),
            },
            other => return Err(format!("unexpected argument '{other}'")),
        }
    }
    Ok(if all { Command::All { example } } else { Command::Run { day, part, example } })
}

fn load(day: u8, example: bool) -> Result<String, String> {
    if example { utils::read_example(day) } else { utils::read_input(day) }
}

fn run_day(day: u8, part: Option<u8>, input: &str) {
    let d = days::get(day).expect("day number already validated");
    for (n, f) in [(1, d.part1), (2, d.part2)] {
        if part.is_some_and(|p| p != n) {
            continue;
        }
        let start = Instant::now();
        let answer = f(input);
        println!("Day {day:02} part {n}: {answer}  ({:?})", start.elapsed());
    }
}

#[cfg(feature = "viz")]
fn render_viz(day: u8) -> Result<(), String> {
    let render = days::viz(day).ok_or_else(|| format!("no visualization for day {day:02}"))?;
    let input = utils::read_input(day)?;
    let out = utils::day_dir(day).join("viz.gif");
    render(&input, &out)?;
    println!("wrote {}", out.display());
    Ok(())
}

#[cfg(not(feature = "viz"))]
fn render_viz(day: u8) -> Result<(), String> {
    Err(format!("viz needs: cargo run --release --features viz -- viz {day}"))
}

fn run(cmd: Command) -> Result<(), String> {
    match cmd {
        Command::Help => println!("{USAGE}"),
        Command::Run { day, part, example } => run_day(day, part, &load(day, example)?),
        Command::All { example } => {
            let mut failed = 0;
            for day in 1..=days::DAY_COUNT {
                let path = if example { utils::example_path(day) } else { utils::input_path(day) };
                match utils::load_optional(&path) {
                    Ok(Some(input)) => run_day(day, None, &input),
                    Ok(None) => println!("Day {day:02}: no input"),
                    Err(e) => {
                        eprintln!("Day {day:02}: error: {e}");
                        failed += 1;
                    }
                }
            }
            if failed > 0 {
                return Err(format!("{failed} day(s) could not load input"));
            }
        }
        Command::Viz { day } => render_viz(day)?,
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match parse_args(&args).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parse_args_run() {
        assert!(matches!(parse_args(&a("3")), Ok(Command::Run { day: 3, part: None, example: false })));
        assert!(matches!(
            parse_args(&a("3 -p 2 -e")),
            Ok(Command::Run { day: 3, part: Some(2), example: true })
        ));
        assert!(matches!(
            parse_args(&a("12 -e -p 1")),
            Ok(Command::Run { day: 12, part: Some(1), example: true })
        ));
    }

    #[test]
    fn parse_args_all_viz_help() {
        assert!(matches!(parse_args(&a("all -e")), Ok(Command::All { example: true })));
        assert!(matches!(parse_args(&a("all")), Ok(Command::All { example: false })));
        assert!(matches!(parse_args(&a("viz 5")), Ok(Command::Viz { day: 5 })));
        assert!(matches!(parse_args(&[]), Ok(Command::Help)));
        assert!(matches!(parse_args(&a("--help")), Ok(Command::Help)));
    }

    #[test]
    fn parse_args_rejects_bad_input() {
        for bad in ["0", "13", "abc", "3 -p 3", "3 -p", "3 --bogus", "viz", "viz 99"] {
            assert!(parse_args(&a(bad)).is_err(), "{bad}");
        }
    }
}
