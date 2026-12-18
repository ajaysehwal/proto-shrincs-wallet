//! Custom Signet wallet and Electrum balance lookup.
mod payment;
mod scheme;

pub use payment::{prepare, verified_transaction};
pub use scheme::{DerivedWallet, SignatureScheme, local_scheme};

use crate::{CliArgs, storage::create_seed};
use bdk_wallet::KeychainKind;
use electrum_client::{Client, ConfigBuilder, ElectrumApi};
use std::{io, path::Path, time::Duration};

pub const ELECTRUM_URL: &str = "ssl://electrs.shrincsnet.com:50002";

pub fn run(cli: CliArgs) -> Result<(), Box<dyn std::error::Error>> {
    let (scheme, args) = cli.into_wallet_args()?;
    let scheme = scheme.unwrap_or_default();
    let (path, len) = scheme.wallet_file();
    println!("SHRINCSnet wallet: {path}");
    let mut choice = String::new();
    let action = match args.as_slice() {
        [] => {
            println!("1. Create new wallet\n2. Open existing wallet");
            io::stdin().read_line(&mut choice)?;
            choice.trim()
        }
        [action] => action.as_str(),
        _ => return Err("Expected new or open".into()),
    };
    let create = match action {
        "new" | "1" => true,
        "open" | "2" => false,
        _ => return Err("Choose 1 (new) or 2 (open)".into()),
    };
    let wallet = if create {
        scheme.derive(&create_seed(Path::new(path), len)?)?.wallet
    } else {
        scheme.unlock()?.wallet
    };
    let address = wallet.peek_address(KeychainKind::External, 0).address;

    if matches!(scheme, SignatureScheme::ShrincsP521) {
        println!("SHRINCS + P-521 (experimental)");
    }
    println!("SHRINCSnet receive address (test coins only): {address}");
    println!("Faucet: https://faucet.shrincsnet.com/");

    let config = ConfigBuilder::new()
        .timeout(Some(Duration::from_secs(10)))
        .retry(1)
        .build();
    let client = Client::from_config(ELECTRUM_URL, config)?;
    let script = address.script_pubkey();
    let balance = client.script_get_balance(&script)?;
    println!("Confirmed: {} sats", balance.confirmed);
    println!("Pending change: {:+} sats", balance.unconfirmed);

    let outputs = client.script_list_unspent(&script)?;
    println!("Unspent outputs: {}", outputs.len());
    for output in outputs {
        let status = match output.height {
            0 => "unconfirmed".to_owned(),
            height => format!("block {height}"),
        };
        println!(
            "  {}:{}  {} sats  ({status})",
            output.tx_hash, output.tx_pos, output.value
        );
    }
    Ok(())
}
