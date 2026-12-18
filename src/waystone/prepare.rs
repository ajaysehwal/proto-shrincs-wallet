use super::wallet;
use bdk_wallet::bitcoin::{
    Address, Amount, Network, OutPoint, ScriptBuf, Transaction, TxOut, Txid,
    consensus::encode::deserialize_hex, hashes::Hash,
};

fn funding(
    source: &str,
    sender: ScriptBuf,
) -> Result<(OutPoint, TxOut), Box<dyn std::error::Error>> {
    if source == "demo" {
        println!("DEMO: synthetic input, no coins. Cannot broadcast.");
        let prev = TxOut {
            value: Amount::from_sat(100_000),
            script_pubkey: sender,
        };
        return Ok((OutPoint::new(Txid::all_zeros(), 0), prev));
    }
    let hex = std::fs::read_to_string(source)?;
    let parent: Transaction = deserialize_hex(hex.trim())?;
    let mut matches = parent
        .output
        .iter()
        .enumerate()
        .filter(|(_, out)| out.script_pubkey == sender);
    let (vout, prev) = matches.next().ok_or("No output for this Waystone wallet")?;
    if matches.next().is_some() || prev.value > Amount::MAX_MONEY {
        return Err("Expected one valid funding output for this wallet".into());
    }
    println!("Offline input: confirmation and unspent status unknown.");
    Ok((
        OutPoint::new(parent.compute_txid(), vout.try_into()?),
        prev.clone(),
    ))
}

pub(super) fn prepare(
    source: &str,
    args: &[String],
    name: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::{fs::File, io::Write, path::Path};
    let (to, amount) = crate::payment_args(args)?;
    let receiver = to
        .parse::<Address<_>>()?
        .require_network(Network::Regtest)?
        .script_pubkey();
    if receiver.len() != 34 || !receiver.as_bytes().starts_with(&[0x52, 0x20]) {
        return Err("Expected a regtest P2MR address".into());
    }
    let path = Path::new("waystone-unsigned.psbt");
    if path.try_exists()? {
        return Err("waystone-unsigned.psbt already exists".into());
    }
    let sender = wallet::sender(name)?;
    let (outpoint, prev) = funding(source, sender.script_pubkey())?;
    // Provisional budget at 2 sat/vB for a single-leaf stateless SHRINCS spend.
    let fee = Amount::from_sat(2 * 1597);
    let psbt = crate::unsigned_payment(outpoint, &prev, receiver, amount, fee)?;
    File::create_new(path)?.write_all(&psbt.serialize())?;
    println!("From: {sender}\nTo: {to}\nInput: {outpoint}");
    println!(
        "waystone-unsigned.psbt: {} sats payment, {} sats change, {} sats estimated fee",
        amount.to_sat(),
        psbt.unsigned_tx.output[1].value.to_sat(),
        fee.to_sat()
    );
    println!("Unsigned TXID: {}", psbt.unsigned_tx.compute_txid());
    Ok(())
}

#[test]
fn demo_payment_round_trip() {
    use bdk_wallet::bitcoin::psbt::Psbt;
    let output = |byte| {
        use bdk_wallet::shrincs::PublicKey;
        wallet::address_for_key(PublicKey::from_bytes([byte; 48]))
            .unwrap()
            .script_pubkey()
    };
    let (point, prev) = funding("demo", output(1)).unwrap();
    let psbt = crate::unsigned_payment(
        point,
        &prev,
        output(2),
        Amount::from_sat(10_000),
        Amount::from_sat(3194),
    )
    .unwrap();
    let decoded = Psbt::deserialize(&psbt.serialize()).unwrap();
    assert_eq!(decoded.inputs[0].witness_utxo.as_ref(), Some(&prev));
    assert!(decoded.inputs[0].final_script_witness.is_none());
    let outputs = decoded.unsigned_tx.output;
    assert_eq!(outputs[0].script_pubkey, output(2));
    assert_eq!(outputs[1].script_pubkey, prev.script_pubkey);
    assert_eq!(outputs[1].value.to_sat(), 86_806);
}
