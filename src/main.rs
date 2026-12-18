use bdk_wallet::KeychainKind;
use bdk_wallet::bitcoin::secp256k1::rand::{RngCore, rngs::OsRng};

use electrum_client::{Client, ConfigBuilder, ElectrumApi};
use shrincs_wallet::SignatureScheme;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    time::Duration,
};

const ELECTRUM_URL: &str = "ssl://electrs.shrincsnet.com:50002";

fn create_seed(path: &Path, len: usize) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if path.try_exists()? {
        return Err("Wallet already exists. Use open or a separate directory.".into());
    }

    let password = rpassword::prompt_password("New wallet passphrase: ")?;
    if password.trim().is_empty() || password != rpassword::prompt_password("Confirm passphrase: ")?
    {
        return Err("Empty or mismatched passphrase".into());
    }
    let mut seed = vec![0u8; len];
    OsRng.try_fill_bytes(&mut seed)?;
    let recipient = age::scrypt::Recipient::new(password.into());
    let encrypted = age::encrypt(&recipient, &seed)?;
    let mut file = fs::File::create_new(path)?;
    file.write_all(&encrypted)?;
    file.sync_all()?;
    Ok(seed)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (scheme, args) = shrincs_wallet::wallet_args()?;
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
