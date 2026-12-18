use crate::{SignatureScheme, local_scheme};
use bdk_wallet::bitcoin::Amount;

#[derive(Default)]
pub enum Protocol {
    #[default]
    ShrincsNet,
    Waystone,
}

/// Validate the protocol and scheme before accessing wallet files or connecting to Electrum.
pub fn wallet_args() -> Result<(Option<SignatureScheme>, Vec<String>), &'static str> {
    CliArgs::parse(false)?.into_wallet_args()
}

pub fn prepare_args() -> Result<(SignatureScheme, String, Amount), Box<dyn std::error::Error>> {
    let (scheme, args) = CliArgs::parse(true)?.into_wallet_args()?;
    let (to, amount) = payment_args(&args)?;
    Ok((local_scheme(scheme)?, to.to_owned(), amount))
}

pub fn payment_args(args: &[String]) -> Result<(&str, Amount), Box<dyn std::error::Error>> {
    let (to, sats) = match args {
        [a, to, b, sats] if a == "--to" && b == "--amount" => (to, sats),
        [a, sats, b, to] if a == "--amount" && b == "--to" => (to, sats),
        _ => return Err("Expected --to ADDRESS --amount SATS".into()),
    };
    let amount = Amount::from_sat(sats.parse()?);
    if amount == Amount::ZERO || amount > Amount::MAX_MONEY {
        return Err("Invalid payment amount in sats".into());
    }
    Ok((to, amount))
}

pub struct CliArgs {
    pub protocol: Protocol,
    pub scheme: Option<String>,
    pub args: Vec<String>,
}

impl CliArgs {
    pub fn parse(payment: bool) -> Result<Self, &'static str> {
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
                    scheme = Some(args.next().ok_or("Missing --scheme value")?);
                }
                "--to" | "--amount" if payment => positional.push(arg),
                flag if flag.starts_with('-') => return Err("Unknown or repeated option"),
                _ => positional.push(arg),
            }
        }
        Ok(Self {
            protocol: protocol.unwrap_or_default(),
            scheme,
            args: positional,
        })
    }

    pub fn into_wallet_args(self) -> Result<(Option<SignatureScheme>, Vec<String>), &'static str> {
        if matches!(self.protocol, Protocol::Waystone) {
            return Err("Waystone is offline only. Use the main CLI for preparation.");
        }
        let scheme = match self.scheme.as_deref() {
            None => None,
            Some("shrincs") => Some(SignatureScheme::Shrincs),
            Some("shrincs-p521") => Some(SignatureScheme::ShrincsP521),
            _ => return Err("Unsupported SHRINCSnet signature scheme"),
        };
        Ok((scheme, self.args))
    }
}

#[test]
fn waystone_cannot_fall_back_to_shrincsnet() {
    let cli = CliArgs {
        protocol: Protocol::Waystone,
        scheme: Some("shrincs".into()),
        args: vec![],
    };
    assert!(cli.into_wallet_args().is_err());
}
