// Watch-only demo: one confirmed SHRINCS input, two P2MR outputs.
use bdk_wallet::bitcoin::{
    Address, Amount, Network, OutPoint, Transaction, TxIn, TxOut, absolute, psbt::Psbt, transaction,
};
use electrum_client::{Client, ElectrumApi};
use std::{env, fs::File, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let mut next_script = || -> Result<_, Box<dyn std::error::Error>> {
        let addr = args
            .next()
            .ok_or("Expected sender and receiver addresses")?;
        let script = addr
            .parse::<Address<_>>()?
            .require_network(Network::Signet)?
            .script_pubkey();
        if !p2mr_script(script.as_bytes()) {
            return Err("Expected a P2MR address".into());
        }
        Ok(script)
    };
    let sender = next_script()?;
    let receiver = next_script()?;
    if sender == receiver {
        return Err("Use a different receiver".into());
    }

    let client = Client::new("ssl://electrs.shrincsnet.com:50002")?;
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

    let payment = Amount::from_sat(10_000);
    // 2 sat/vB for a stateless signature and one Merkle sibling.
    let fee = Amount::from_sat(2 * 1605);
    let change = prev
        .value
        .checked_sub(payment + fee)
        .ok_or("Insufficient funds")?;
    if change < sender.minimal_non_dust() {
        return Err("Dust change".into());
    }
    let mut psbt = Psbt::from_unsigned_tx(Transaction {
        version: transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: OutPoint::new(coin.tx_hash, coin.tx_pos.try_into()?),
            ..Default::default()
        }],
        output: vec![
            TxOut {
                value: payment,
                script_pubkey: receiver,
            },
            TxOut {
                value: change,
                script_pubkey: sender,
            },
        ],
    })?;
    psbt.inputs[0].witness_utxo = Some(prev.clone());
    File::create_new("unsigned.psbt")?.write_all(&psbt.serialize())?;
    println!("unsigned.psbt: {payment} payment, {change} change, {fee} fee");
    Ok(())
}

fn p2mr_script(script: &[u8]) -> bool {
    script.len() == 34 && script.starts_with(&[0x52, 0x20])
}
