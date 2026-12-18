use super::SignatureScheme;
use crate::payment::unsigned_payment;
use bdk_wallet::{
    bitcoin::{Amount, OutPoint, ScriptBuf, Transaction, TxOut, Txid, psbt::Psbt},
    p2mr,
};

/// Build the unsigned payment from a checked funding output.
pub fn prepare(
    scheme: SignatureScheme,
    outpoint: OutPoint,
    prev: &TxOut,
    receiver: ScriptBuf,
    payment: Amount,
) -> Result<Psbt, Box<dyn std::error::Error>> {
    // One stateless input, one Merkle sibling and two P2MR outputs at 2 sat/vB.
    let vbytes = match scheme {
        SignatureScheme::Shrincs => 1605,
        SignatureScheme::ShrincsP521 => 1655, // P-521 signature + larger leaf script
    };
    let fee = Amount::from_sat(2 * vbytes);
    unsigned_payment(outpoint, prev, receiver, payment, fee)
}

/// Offline checks shared by the broadcast command and the synthetic payment test.
pub fn verified_transaction(
    psbt: Psbt,
    selected: Option<SignatureScheme>,
    expected: Txid,
) -> Result<Transaction, Box<dyn std::error::Error>> {
    if psbt.inputs.len() != 1 {
        return Err("Expected a single input".into());
    }
    let spend = p2mr::verify_finalized_psbt_input(&psbt, 0)?;
    let detected = match spend.leaf.keys() {
        [p2mr::MrKey::Shrincs(_)] => SignatureScheme::Shrincs,
        [p2mr::MrKey::Hybrid(_, _)] => SignatureScheme::ShrincsP521,
        _ => return Err("Unsupported spending policy".into()),
    };
    if selected.is_some_and(|scheme| scheme != detected) {
        return Err("Signed input does not match --scheme".into());
    }
    let tx = psbt.extract_tx()?;
    if tx.compute_txid() != expected {
        return Err("Transaction ID differs from reviewed payment".into());
    }
    Ok(tx)
}
