// Broadcast only the reviewed, finalized SHRINCSnet transaction.
use bdk_wallet::bitcoin::psbt::Psbt;
use electrum_client::{Client, ElectrumApi};
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (selected, args) = shrincs_wallet::wallet_args()?;
    let [expected] = args.as_slice() else {
        return Err("Expected reviewed transaction ID".into());
    };
    let psbt = Psbt::deserialize(&fs::read("signed.psbt")?)?;
    let tx = shrincs_wallet::verified_transaction(psbt, selected, expected.parse()?)?;
    let client = Client::new(shrincs_wallet::shrincsnet::ELECTRUM_URL)?;
    let txid = client.transaction_broadcast(&tx)?;
    if txid != tx.compute_txid() {
        return Err("Unexpected transaction ID from Electrum".into());
    }
    println!("https://mempool.shrincsnet.com/tx/{txid}");
    Ok(())
}
