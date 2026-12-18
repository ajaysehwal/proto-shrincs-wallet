# SHRINCS wallet prototype

A Rust CLI for receiving P2MR outputs and making stateless SHRINCS payments on [SHRINCSnet](https://shrincsnet.com/), a custom Bitcoin Signet. It uses experimental forks of [BDK](https://github.com/shrincsnet/bdk-dev/tree/feat/p2mr) and [Miniscript](https://github.com/shrincsnet/rust-miniscript-dev/tree/p2mr).

**Test coins only.** This prototype is unaudited. Never use real funds or an existing wallet seed. Several networks share the `tb1z` prefix. The CLI uses the public SHRINCSnet Electrum server for balances, transaction data and broadcast.

## Run the wallet

With Rust and Cargo installed, run these commands from the repository root.

```sh
cargo build --locked --bins --examples
cargo run --locked
```

The first run creates an encrypted `.shrincs-wallet-v1.age` file in the working directory. Keep the file and its passphrase private. Run again from the same directory to unlock the same address and refresh its balance. Get test sats from the [faucet](https://faucet.shrincsnet.com/).

To create a second wallet, run the binary from a separate directory.

```sh
mkdir wallet-b
(cd wallet-b && ../target/debug/shrincs-wallet)
```

## Make a test payment

The examples support one confirmed input and one payment of 10,000 sats. The fee is fixed at 3,210 sats. Change returns to the sender's address. Each wallet has one address with two identical SHRINCS leaves and no elliptic-curve fallback.

1. Set `SENDER` and `RECEIVER` to the two addresses. From the sender's directory at the repository root, create `unsigned.psbt`.

   ```sh
   cargo run --locked --example prepare -- "$SENDER" "$RECEIVER"
   ```

2. Inspect the PSBT locally. Check the funding outpoint, recipient, amount, fee and change. Record the transaction ID and the SHA-256 of the reviewed file. On macOS, use `shasum -a 256 unsigned.psbt` for the file hash.

3. Set `REVIEWED_SHA256` to that file hash. The offline signer verifies the signature before writing `signed.psbt`. Anyone with that file can broadcast the payment.

   ```sh
   cargo run --locked --offline --example sign -- "$REVIEWED_SHA256"
   ```

4. Only when ready to send, set `REVIEWED_TXID` to the transaction ID, which differs from the file hash. This command broadcasts the payment.

   ```sh
   cargo run --locked --example broadcast -- "$REVIEWED_TXID"
   ```

Run Wallet B again to check the incoming output. The examples refuse to overwrite PSBT files. Move previous files to private storage before repeating the exercise.
