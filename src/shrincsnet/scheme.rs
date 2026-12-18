//! SHRINCSnet key material and spending policies.
use crate::storage::unlock_seed;
use bdk_wallet::{Wallet, bitcoin::Network, p2mr, shrincs};

#[derive(Default, PartialEq)]
pub enum SignatureScheme {
    #[default]
    Shrincs,
    ShrincsP521,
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
        self.derive(&unlock_seed(self.wallet_file().0)?)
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
