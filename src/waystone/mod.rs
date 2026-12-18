//! Offline regtest experiments. No network access or transaction signing.
mod check;
mod prepare;
mod wallet;

pub fn run(args: &[String], scheme: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    match args {
        [cmd] if cmd == "check" => check::check(scheme),
        [cmd] if matches!(cmd.as_str(), "preview" | "new" | "open") => wallet::address(cmd, scheme),
        [cmd, source, args @ ..] if cmd == "prepare" => prepare::prepare(source, args, scheme),
        _ => Err(
            "Waystone: use check, preview, new, open or prepare SOURCE --to ADDRESS --amount SATS"
                .into(),
        ),
    }
}
