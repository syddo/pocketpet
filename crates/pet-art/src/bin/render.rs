use std::process::ExitCode;

fn main() -> ExitCode {
    // Placeholder until M0: `render -- <file>` writes a PNG scaled 10x.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("usage: render -- <file>");
        return ExitCode::from(2);
    }
    println!("render placeholder: {}", args.join(" "));
    ExitCode::SUCCESS
}
