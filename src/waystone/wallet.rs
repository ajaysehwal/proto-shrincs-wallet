use bdk_wallet::{
    bitcoin::{
        Address, Network, Script, ScriptBuf, WitnessProgram, WitnessVersion,
        hashes::Hash,
        opcodes::all::OP_CHECKSIG,
        secp256k1::rand::{RngCore, rngs::OsRng},
        taproot::{LeafVersion, TapLeafHash},
    },
    shrincs::{PublicKey, Structure, scheme},
};

fn preview_script(public: PublicKey) -> ScriptBuf {
    let mut key = [0u8; 49];
    key[0] = 0x01; // Provisional SHRINCSnet prefix.
    key[1..].copy_from_slice(public.as_bytes());
    ScriptBuf::builder()
        .push_slice(key)
        .push_opcode(OP_CHECKSIG)
        .into_script()
}

fn preview_address(script: &Script) -> Result<(TapLeafHash, Address), Box<dyn std::error::Error>> {
    // Single leaf, using the earlier SHRINCSnet leaf version provisionally.
    let root = TapLeafHash::from_script(script, LeafVersion::from_consensus(0xc2)?);
    let program = WitnessProgram::new(WitnessVersion::V2, root.as_byte_array())?;
    Ok((
        root,
        Address::from_witness_program(program, Network::Regtest),
    ))
}

const WALLET_FILE: &str = ".shrincs-wallet-waystone-v1.age";

fn wallet_key(action: &str, name: Option<&str>) -> Result<PublicKey, Box<dyn std::error::Error>> {
    if name.unwrap_or("shrincs") != "shrincs" {
        return Err("Waystone wallets support only --scheme shrincs".into());
    }
    let seed = match action {
        "preview" => {
            println!("Disposable key.");
            let mut seed = vec![0; 48];
            OsRng.try_fill_bytes(&mut seed)?;
            seed
        }
        "new" => crate::storage::create_seed(WALLET_FILE.as_ref(), 48)?,
        "open" => crate::storage::unlock_seed(WALLET_FILE)?,
        _ => return Err("Expected preview, new or open".into()),
    };
    let (_, public) = scheme::keygen(seed.as_slice().try_into()?, Structure::unbalanced(8))?;
    Ok(public)
}

pub(super) fn address(action: &str, name: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let public = wallet_key(action, name)?;
    let script = preview_script(public);
    let (root, address) = preview_address(&script)?;
    println!("Experimental Waystone / SHRINCS / regtest. DO NOT FUND.");
    println!("Public key: {public}\nScript: {script:x}\nMerkle root: {root}\nAddress: {address}");
    Ok(())
}

pub(super) fn sender(name: Option<&str>) -> Result<Address, Box<dyn std::error::Error>> {
    address_for_key(wallet_key("open", name)?)
}

pub(super) fn address_for_key(public: PublicKey) -> Result<Address, Box<dyn std::error::Error>> {
    let script = preview_script(public);
    Ok(preview_address(&script)?.1)
}

#[test]
fn single_leaf_preview() {
    let script = preview_script(PublicKey::from_bytes(std::array::from_fn(|i| i as u8)));
    let (root, address) = preview_address(&script).unwrap();
    assert_eq!(
        root.to_string(),
        "46176fd6b8a108b53eba69b833b6a8b1f2ca5d609db8508e6190a6886cfaa216"
    );
    assert!(address.to_string().starts_with("bcrt1z"));
    assert_eq!(
        address.script_pubkey().to_hex_string(),
        format!("5220{root}")
    );
}

#[test]
fn reject_hybrid_address() {
    assert!(address("preview", Some("shrincs-p521")).is_err());
}
