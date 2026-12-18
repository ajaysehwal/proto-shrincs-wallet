use bdk_wallet::{
    bitcoin::secp256k1::{
        Keypair, Message, Secp256k1,
        rand::{RngCore, rngs::OsRng},
    },
    shrincs::{Structure, scheme},
};

pub(super) fn check(name: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let name = name.unwrap_or("shrincs");
    match name {
        "shrincs" | "shrincs-secp256k1" => {}
        "shrincs-p521" | "p521" => {
            return Err(
                "Waystone proposes 131-byte P-521 signatures. The pinned fork uses 132 bytes."
                    .into(),
            );
        }
        _ => return Err("Supported offline checks: shrincs, shrincs-secp256k1".into()),
    }
    println!("Waystone research only: {name}. Disposable keys, no network or wallet access.");
    let mut seed = [0; 48];
    OsRng.try_fill_bytes(&mut seed)?;
    let (secret, public) = scheme::keygen(&seed, Structure::unbalanced(8))?;
    let digest = [42; 32];
    let mut message = digest.to_vec();
    if name == "shrincs-secp256k1" {
        let secp = Secp256k1::new();
        let pair = Keypair::new(&secp, &mut OsRng);
        let key = pair.x_only_public_key().0;
        let challenge = Message::from_digest(digest);
        let sig = secp.sign_schnorr_no_aux_rand(&challenge, &pair);
        secp.verify_schnorr(&sig, &challenge, &key)?;
        // Exercise the proposed nesting with a local test message.
        message.extend_from_slice(sig.as_ref());
        println!("BIP340 signature verified.");
    }
    let ctx = b"proto-shrincs-wallet/waystone-check";
    let sig = scheme::sign(&message, ctx, &secret, None, None)?;
    if !scheme::verify(&message, &sig, ctx, &public) {
        return Err("SHRINCS verification failed".into());
    }
    // In the hybrid case this changes the enclosed Schnorr signature.
    *message.last_mut().unwrap() ^= 1;
    if scheme::verify(&message, &sig, ctx, &public) {
        return Err("Altered message accepted".into());
    }
    println!(
        "Stateless SHRINCS verified ({} bytes). Altered message rejected.",
        sig.len()
    );
    Ok(())
}

#[test]
fn hybrid_binds_schnorr_signature() {
    check(Some("shrincs-secp256k1")).unwrap();
}
