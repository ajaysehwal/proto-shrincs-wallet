// Broadcast only the reviewed, finalized SHRINCSnet transaction.
use bdk_wallet::{bitcoin::psbt::Psbt, p2mr};
use electrum_client::{Client, ElectrumApi};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let expected = env::args()
        .nth(1)
        .ok_or("Expected reviewed transaction ID")?;
    let psbt = Psbt::deserialize(&fs::read("signed.psbt")?)?;
    if psbt.inputs.len() != 1 || psbt.unsigned_tx.compute_txid().to_string() != expected {
        return Err("Unexpected transaction".into());
    }
    p2mr::verify_finalized_psbt_input(&psbt, 0)?;
    let tx = psbt.extract_tx()?;
    let client = Client::new("ssl://electrs.shrincsnet.com:50002")?;
    let txid = client.transaction_broadcast(&tx)?;
    if txid != tx.compute_txid() {
        return Err("Unexpected transaction ID from Electrum".into());
    }
    println!("https://mempool.shrincsnet.com/tx/{txid}");
    Ok(())
}
