use bdk_wallet::bitcoin::{
    Network,
    secp256k1::rand::{RngCore, rngs::OsRng},
};
use bdk_wallet::{KeychainKind, Wallet, p2mr, shrincs};

use electrum_client::{Client, ConfigBuilder, ElectrumApi};
use std::{fs, io::Write, path::Path, time::Duration};

const ELECTRUM_URL: &str = "ssl://electrs.shrincsnet.com:50002";

fn wallet_seed() -> Result<[u8; 48], Box<dyn std::error::Error>> {
    let path = Path::new(".shrincs-wallet-v1.age");
    if path.try_exists()? {
        let password = rpassword::prompt_password("Wallet passphrase: ")?;
        let identity = age::scrypt::Identity::new(password.into());
        let seed = age::decrypt(&identity, &fs::read(path)?)?;
        return seed
            .try_into()
            .map_err(|_| "Invalid wallet seed length".into());
    }

    let password = rpassword::prompt_password("New wallet passphrase: ")?;
    if password.trim().is_empty() || password != rpassword::prompt_password("Confirm passphrase: ")?
    {
        return Err("Empty or mismatched passphrase".into());
    }
    let mut seed = [0u8; 48];
    OsRng.try_fill_bytes(&mut seed)?;
    let recipient = age::scrypt::Recipient::new(password.into());
    let encrypted = age::encrypt(&recipient, &seed)?;
    let mut file = fs::File::create_new(path)?;
    file.write_all(&encrypted)?;
    file.sync_all()?;
    Ok(seed)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Wallet v1 uses an unbalanced depth-8 tree and a duplicated SHRINCS leaf.
    let seed = wallet_seed()?;
    let (_, public_key) = shrincs::scheme::keygen(&seed, shrincs::Structure::unbalanced(8))?;

    // The experimental node requires a nonzero Merkle depth for SHRINCS.
    let wallet = Wallet::create_single(p2mr::shrincs_descriptor(&public_key))
        .network(Network::Signet)
        .create_wallet_no_persist()?;
    let address = wallet.peek_address(KeychainKind::External, 0).address;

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
