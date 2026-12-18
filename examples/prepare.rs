// Prepare a payment from the encrypted wallet in the working directory.
use bdk_wallet::{
    KeychainKind,
    bitcoin::{
        Address, Network, OutPoint,
        hashes::{Hash, sha256},
    },
};
use electrum_client::{Client, ElectrumApi};
use std::{fs::File, io::Write, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (scheme, to, amount) = shrincs_wallet::prepare_args()?;
    let receiver = to
        .parse::<Address<_>>()?
        .require_network(Network::Signet)?
        .script_pubkey();
    if !p2mr_script(receiver.as_bytes()) {
        return Err("Expected a P2MR address".into());
    }
    if amount < receiver.minimal_non_dust() {
        return Err("Dust payment".into());
    }
    let path = Path::new("unsigned.psbt");
    if path.try_exists()? {
        return Err(
            "unsigned.psbt already exists. Move the previous PSBT to private storage first.".into(),
        );
    }
    let address = scheme
        .unlock()?
        .wallet
        .peek_address(KeychainKind::External, 0)
        .address;
    let sender = address.script_pubkey();
    if sender == receiver {
        return Err("Use a different receiver".into());
    }
    println!("From: {address}\nTo: {to}");
    let client = Client::new(shrincs_wallet::shrincsnet::ELECTRUM_URL)?;
    let coins = client.script_list_unspent(&sender)?;
    let [coin] = coins.as_slice() else {
        return Err("Expected exactly one UTXO".into());
    };
    let parent = client.transaction_get(&coin.tx_hash)?;
    let prev = parent.output.get(coin.tx_pos).ok_or("Missing output")?;
    if coin.height == 0
        || parent.compute_txid() != coin.tx_hash
        || prev.script_pubkey != sender
        || prev.value.to_sat() != coin.value
    {
        return Err("Unconfirmed or inconsistent funding output".into());
    }

    let outpoint = OutPoint::new(coin.tx_hash, coin.tx_pos.try_into()?);
    let psbt = shrincs_wallet::prepare(scheme, outpoint, prev, receiver, amount)?;
    let outputs = &psbt.unsigned_tx.output;
    let bytes = psbt.serialize();
    File::create_new(path)?.write_all(&bytes)?;
    println!(
        "unsigned.psbt: {} sats payment, {} sats change, {} sats fee",
        outputs[0].value.to_sat(),
        outputs[1].value.to_sat(),
        psbt.fee()?.to_sat()
    );
    println!("TXID (broadcast): {}", psbt.unsigned_tx.compute_txid());
    println!("PSBT SHA-256 (sign): {}", sha256::Hash::hash(&bytes));
    Ok(())
}

fn p2mr_script(script: &[u8]) -> bool {
    script.len() == 34 && script.starts_with(&[0x52, 0x20])
}
