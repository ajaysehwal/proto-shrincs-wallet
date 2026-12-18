//! Passphrase-encrypted seed files shared by both protocols.
use bdk_wallet::bitcoin::secp256k1::rand::{RngCore, rngs::OsRng};
use std::{fs, io::Write, path::Path};

pub(crate) fn create_seed(path: &Path, len: usize) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    if path.try_exists()? {
        return Err("Wallet already exists. Use open or a separate directory.".into());
    }

    let password = rpassword::prompt_password("New wallet passphrase: ")?;
    if password.trim().is_empty() || password != rpassword::prompt_password("Confirm passphrase: ")?
    {
        return Err("Empty or mismatched passphrase".into());
    }
    let mut seed = vec![0u8; len];
    OsRng.try_fill_bytes(&mut seed)?;
    let recipient = age::scrypt::Recipient::new(password.into());
    let encrypted = age::encrypt(&recipient, &seed)?;
    let mut file = fs::File::create_new(path)?;
    file.write_all(&encrypted)?;
    file.sync_all()?;
    Ok(seed)
}

pub fn unlock_seed(path: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let encrypted = std::fs::read(path)?;
    let password = rpassword::prompt_password("Wallet passphrase: ")?;
    let identity = age::scrypt::Identity::new(password.into());
    Ok(age::decrypt(&identity, &encrypted)?)
}
