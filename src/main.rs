fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(engram::cli::run(std::env::args_os().skip(1)))
}
