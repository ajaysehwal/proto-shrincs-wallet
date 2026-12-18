use bdk_wallet::{
    Wallet,
    bitcoin::{
        Amount, Network, OutPoint, ScriptBuf, Transaction, TxIn, TxOut, Txid, absolute, psbt::Psbt,
        transaction,
    },
    p2mr, shrincs,
};

#[derive(Default)]
enum Protocol {
    #[default]
    ShrincsNet,
    Waystone,
}

#[derive(Default, PartialEq)]
pub enum SignatureScheme {
    #[default]
    Shrincs,
    ShrincsP521,
}

/// Validate the protocol and scheme before accessing wallet files or connecting to Electrum.
pub fn wallet_args() -> Result<(Option<SignatureScheme>, Vec<String>), &'static str> {
    parse_args(false)
}

pub fn prepare_args() -> Result<(SignatureScheme, String, Amount), Box<dyn std::error::Error>> {
    let (scheme, args) = parse_args(true)?;
    let (to, sats) = match args.as_slice() {
        [a, to, b, sats] if a == "--to" && b == "--amount" => (to, sats),
        [a, sats, b, to] if a == "--amount" && b == "--to" => (to, sats),
        _ => return Err("Expected --to ADDRESS --amount SATS".into()),
    };
    let amount = Amount::from_sat(sats.parse()?);
    if amount == Amount::ZERO || amount > Amount::MAX_MONEY {
        return Err("Invalid payment amount in sats".into());
    }
    Ok((local_scheme(scheme)?, to.clone(), amount))
}

pub fn local_scheme(
    selected: Option<SignatureScheme>,
) -> Result<SignatureScheme, Box<dyn std::error::Error>> {
    use SignatureScheme::{Shrincs, ShrincsP521};
    if let Some(scheme) = selected {
        return Ok(scheme);
    }
    let exists = |s: SignatureScheme| std::path::Path::new(s.wallet_file().0).try_exists();
    match (exists(Shrincs)?, exists(ShrincsP521)?) {
        (true, false) => Ok(Shrincs),
        (false, true) => Ok(ShrincsP521),
        (true, true) => Err("Choose --scheme shrincs or shrincs-p521".into()),
        _ => Err("Run in the sender's wallet directory".into()),
    }
}

fn parse_args(payment: bool) -> Result<(Option<SignatureScheme>, Vec<String>), &'static str> {
    let mut args = std::env::args().skip(1);
    let mut protocol = None;
    let mut scheme = None;
    let mut positional = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--protocol" if protocol.is_none() => {
                protocol = Some(match args.next().as_deref() {
                    Some("shrincsnet") => Protocol::ShrincsNet,
                    Some("waystone") => Protocol::Waystone,
                    _ => return Err("Expected --protocol shrincsnet or --protocol waystone"),
                });
            }
            "--scheme" if scheme.is_none() => {
                scheme = Some(match args.next().as_deref() {
                    Some("shrincs") => SignatureScheme::Shrincs,
                    Some("shrincs-p521") => SignatureScheme::ShrincsP521,
                    Some(
                        "p521" | "shrincs-secp256k1" | "p521-secp256k1" | "shrincs-p521-secp256k1",
                    ) => return Err("Unsupported signature scheme"),
                    _ => return Err("Missing or unknown --scheme value"),
                });
            }
            "--to" | "--amount" if payment => positional.push(arg),
            flag if flag.starts_with('-') => return Err("Unknown or repeated option"),
            _ => positional.push(arg),
        }
    }
    match protocol.unwrap_or_default() {
        Protocol::ShrincsNet => Ok((scheme, positional)),
        Protocol::Waystone => Err("Waystone is not implemented yet. No wallet action taken."),
    }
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

pub struct DerivedWallet {
    pub wallet: Wallet,
    pub secret: shrincs::SecretKey,
    pub p521: Option<p2mr::p521::SecretKey>,
}

impl SignatureScheme {
    pub fn wallet_file(&self) -> (&'static str, usize) {
        match self {
            Self::Shrincs => (".shrincs-wallet-v1.age", 48),
            Self::ShrincsP521 => (".shrincs-wallet-hybrid-v1.age", 80),
        }
    }

    pub fn unlock(&self) -> Result<DerivedWallet, Box<dyn std::error::Error>> {
        let encrypted = std::fs::read(self.wallet_file().0)?;
        let password = rpassword::prompt_password("Wallet passphrase: ")?;
        let identity = age::scrypt::Identity::new(password.into());
        self.derive(&age::decrypt(&identity, &encrypted)?)
    }

    pub fn derive(&self, seed: &[u8]) -> Result<DerivedWallet, Box<dyn std::error::Error>> {
        if seed.len() != self.wallet_file().1 {
            return Err("Invalid wallet seed length".into());
        }
        let (shrincs_seed, p521_seed) = seed.split_at(48);
        let (secret, public_key) =
            shrincs::scheme::keygen(shrincs_seed.try_into()?, shrincs::Structure::unbalanced(8))?;
        let p521 =
            matches!(self, Self::ShrincsP521).then(|| p2mr::p521::SecretKey::from_seed(p521_seed));
        let descriptor = match &p521 {
            None => p2mr::shrincs_descriptor(&public_key),
            Some(key) => {
                let p521 = key.public_key();
                // Nonzero depth on SHRINCSnet, with no P-521-only fallback.
                let leaf = format!("pk_mr(hybrid({public_key},{p521}))");
                format!("mr({{{leaf},{leaf}}})")
            }
        };
        let wallet = Wallet::create_single(descriptor)
            .network(Network::Signet)
            .create_wallet_no_persist()?;

        Ok(DerivedWallet {
            wallet,
            secret,
            p521,
        })
    }
}

/// Build the unsigned payment from a checked funding output.
pub fn prepare(
    scheme: SignatureScheme,
    outpoint: OutPoint,
    prev: &TxOut,
    receiver: ScriptBuf,
    payment: Amount,
) -> Result<Psbt, Box<dyn std::error::Error>> {
    let sender = &prev.script_pubkey;
    if sender == &receiver {
        return Err("Use a different receiver".into());
    }
    if payment < receiver.minimal_non_dust() {
        return Err("Dust payment".into());
    }
    // One stateless input, one Merkle sibling and two P2MR outputs at 2 sat/vB.
    let vbytes = match scheme {
        SignatureScheme::Shrincs => 1605,
        SignatureScheme::ShrincsP521 => 1655, // P-521 signature + larger leaf script
    };
    let fee = Amount::from_sat(2 * vbytes);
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
