// Offline companion to prepare.rs. Pass the SHA-256 of the reviewed PSBT.
use bdk_wallet::{
    KeychainKind, Wallet,
    bitcoin::{
        Network,
        hashes::{Hash, sha256},
        psbt::Psbt,
    },
    miniscript::psbt::PsbtExt,
    p2mr,
    shrincs::{self, ShrincsSigner, SignatureKind},
};
use std::{env, fs, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let expected = env::args().nth(1).ok_or("Expected reviewed PSBT SHA-256")?;
    let bytes = fs::read("unsigned.psbt")?;
    if sha256::Hash::hash(&bytes).to_string() != expected {
        return Err("PSBT differs from reviewed file".into());
    }
    let mut psbt = Psbt::deserialize(&bytes)?;
    if psbt.inputs.len() != 1 || psbt.outputs.len() != 2 || psbt.inputs[0].sighash_type.is_some() {
        return Err("Expected a single-input prepare.rs payment".into());
    }
    let encrypted = fs::read(".shrincs-wallet-v1.age")?;
    let password = rpassword::prompt_password("Wallet A passphrase: ")?;
    let seed = age::decrypt(&age::scrypt::Identity::new(password.into()), &encrypted)?;
    let (secret, public) = shrincs::scheme::keygen(
        seed.as_slice().try_into()?,
        shrincs::Structure::unbalanced(8),
    )?;
    let wallet = Wallet::create_single(p2mr::shrincs_descriptor(&public))
        .network(Network::Signet)
        .create_wallet_no_persist()?;
    let descriptor = wallet
        .public_descriptor(KeychainKind::External)
        .at_derivation_index(0)?;
    psbt.update_input_with_descriptor(0, &descriptor)?;
    if psbt.unsigned_tx.output[1].script_pubkey != descriptor.script_pubkey() {
        return Err("Change does not return to Wallet A".into());
    }

    let mut signer = ShrincsSigner::stateless(secret);
    let signatures = p2mr::sign_pqc(&mut psbt, &mut signer, None, None)?;
    if signatures.len() != 1
        || signatures[0].shrincs != Some(SignatureKind::Stateless)
        || !wallet.finalize_psbt(&mut psbt)?
    {
        return Err("Stateless signing or finalization failed".into());
    }
    p2mr::verify_finalized_psbt_input(&psbt, 0)?;
    let mut file = fs::File::create_new("signed.psbt")?;
    file.write_all(&psbt.serialize())?;
    file.sync_all()?;
    println!("Stateless SHRINCS verified locally. Saved signed.psbt. No broadcast.");
    Ok(())
}
