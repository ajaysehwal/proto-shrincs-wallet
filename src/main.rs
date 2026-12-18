use shrincs_wallet::{CliArgs, Protocol, shrincsnet, waystone};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = CliArgs::parse(true)?;
    match cli.protocol {
        Protocol::ShrincsNet => shrincsnet::run(cli),
        Protocol::Waystone => waystone::run(&cli.args, cli.scheme.as_deref()),
    }
}
