// Offline companion to prepare.rs. Pass the SHA-256 of the reviewed PSBT.
use bdk_wallet::{
    KeychainKind,
    bitcoin::{
        hashes::{Hash, sha256},
        psbt::Psbt,
    },
    miniscript::psbt::PsbtExt,
    p2mr,
    shrincs::{ShrincsSigner, SignatureKind},
};
use std::{fs, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (scheme, args) = shrincs_wallet::wallet_args()?;
    let [expected] = args.as_slice() else {
        return Err("Expected reviewed PSBT SHA-256".into());
    };
    let bytes = fs::read("unsigned.psbt")?;
    if sha256::Hash::hash(&bytes).to_string() != *expected {
        return Err("PSBT differs from reviewed file".into());
    }
    let psbt = Psbt::deserialize(&bytes)?;
    if psbt.inputs.len() != 1 || psbt.outputs.len() != 2 || psbt.inputs[0].sighash_type.is_some() {
        return Err("Expected a single-input prepare.rs payment".into());
    }
    let scheme = shrincs_wallet::local_scheme(scheme)?;
    let psbt = sign(psbt, scheme.unlock()?)?;
    let mut file = fs::File::create_new("signed.psbt")?;
    file.write_all(&psbt.serialize())?;
    file.sync_all()?;
    println!("Verified locally. Saved signed.psbt. No broadcast.");
    Ok(())
}

fn sign(
    mut psbt: Psbt,
    keys: shrincs_wallet::DerivedWallet,
) -> Result<Psbt, Box<dyn std::error::Error>> {
    let shrincs_wallet::DerivedWallet {
        wallet,
        secret,
        p521,
    } = keys;
    let descriptor = wallet
        .public_descriptor(KeychainKind::External)
        .at_derivation_index(0)?;
    psbt.update_input_with_descriptor(0, &descriptor)?;
    if psbt.unsigned_tx.output[1].script_pubkey != descriptor.script_pubkey() {
        return Err("Change does not return to Wallet A".into());
    }

    let mut signer = ShrincsSigner::stateless(secret);
    let signatures = p2mr::sign_pqc(&mut psbt, &mut signer, p521.as_ref(), None)?;
    if signatures.len() != 1
        || signatures[0].shrincs != Some(SignatureKind::Stateless)
        || !wallet.finalize_psbt(&mut psbt)?
    {
        return Err("Stateless signing or finalization failed".into());
    }
    let spend = p2mr::verify_finalized_psbt_input(&psbt, 0)?;
    if spend.leaf.keys()[0].p521().is_some() != p521.is_some() {
        return Err("Unexpected signature scheme".into());
    }
    Ok(psbt)
}

#[test]
fn hybrid_requires_both_signatures() {
    use bdk_wallet::bitcoin::{Amount, OutPoint, TxOut, Witness};
    use p2mr::VerifyError::{InvalidP521Signature, InvalidShrincsSignature};
    use shrincs_wallet::{
        SignatureScheme::{Shrincs, ShrincsP521},
        verified_transaction,
    };

    let keys = ShrincsP521.derive(&[42; 80]).unwrap();
    let address = keys.wallet.peek_address(KeychainKind::External, 0).address;
    let prev = TxOut {
        value: Amount::from_sat(100_000),
        script_pubkey: address.script_pubkey(),
    };
    let receiver = Shrincs
        .derive(&[7; 48])
        .unwrap()
        .wallet
        .peek_address(KeychainKind::External, 0)
        .address
        .script_pubkey();
    let psbt = shrincs_wallet::prepare(
        ShrincsP521,
        OutPoint::null(),
        &prev,
        receiver.clone(),
        Amount::from_sat(12_345),
    )
    .unwrap();
    assert_eq!(
        psbt.unsigned_tx.output[0],
        TxOut {
            value: Amount::from_sat(12_345),
            script_pubkey: receiver
        }
    );
    assert_eq!(psbt.unsigned_tx.output[1].value.to_sat(), 84_345);
    assert!(psbt.inputs[0].final_script_witness.is_none());
    let txid = psbt.unsigned_tx.compute_txid();
    let signed = sign(Psbt::deserialize(&psbt.serialize()).unwrap(), keys).unwrap();
    assert_eq!(
        signed.fee().unwrap().to_sat(),
        2 * signed.clone().extract_tx().unwrap().vsize() as u64
    );
    let mut check = Psbt::deserialize(&signed.serialize()).unwrap();
    verified_transaction(check.clone(), None, txid).unwrap();
    verified_transaction(check.clone(), Some(ShrincsP521), txid).unwrap();
    assert!(verified_transaction(check.clone(), Some(Shrincs), txid).is_err());
    assert!(verified_transaction(check.clone(), None, OutPoint::null().txid).is_err());

    // The witness starts with P-521, then SHRINCS, then the sighash byte.
    for (offset, expected) in [
        (1, InvalidP521Signature(0)),
        (p2mr::P521_SIGNATURE_SIZE + 1, InvalidShrincsSignature(0)),
    ] {
        let mut items = signed.inputs[0]
            .final_script_witness
            .as_ref()
            .unwrap()
            .to_vec();
        items[0][offset] ^= 1;
        check.inputs[0].final_script_witness = Some(Witness::from_slice(&items));
        assert_eq!(
            p2mr::verify_finalized_psbt_input(&check, 0).unwrap_err(),
            expected
        );
    }
}
