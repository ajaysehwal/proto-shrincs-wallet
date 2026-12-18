//! One input, one payment and change back to the sender.
use bdk_wallet::bitcoin::{
    Amount, OutPoint, ScriptBuf, Transaction, TxIn, TxOut, absolute, psbt::Psbt, transaction,
};

pub fn unsigned_payment(
    outpoint: OutPoint,
    prev: &TxOut,
    receiver: ScriptBuf,
    payment: Amount,
    fee: Amount,
) -> Result<Psbt, Box<dyn std::error::Error>> {
    let sender = &prev.script_pubkey;
    if sender == &receiver {
        return Err("Use a different receiver".into());
    }
    if payment < receiver.minimal_non_dust() {
        return Err("Dust payment".into());
    }
    let change = prev
        .value
        .checked_sub(payment)
        .and_then(|left| left.checked_sub(fee))
        .ok_or("Insufficient funds")?;
    if change < sender.minimal_non_dust() {
        return Err("Dust change".into());
    }
    let mut psbt = Psbt::from_unsigned_tx(Transaction {
        version: transaction::Version::TWO,
        lock_time: absolute::LockTime::ZERO,
        input: vec![TxIn {
            previous_output: outpoint,
            ..Default::default()
        }],
        output: vec![
            TxOut {
                value: payment,
                script_pubkey: receiver,
            },
            TxOut {
                value: change,
                script_pubkey: sender.clone(),
            },
        ],
    })?;
    psbt.inputs[0].witness_utxo = Some(prev.clone());
    Ok(psbt)
}
