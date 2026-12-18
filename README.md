# SHRINCS wallet prototype

A Rust CLI for receiving P2MR outputs and making stateless SHRINCS payments on [SHRINCSnet](https://shrincsnet.com/), a custom Bitcoin Signet. It uses experimental forks of [BDK](https://github.com/shrincsnet/bdk-dev/tree/feat/p2mr) and [Miniscript](https://github.com/shrincsnet/rust-miniscript-dev/tree/p2mr).

**Test coins only.** This prototype is unaudited. Never use real funds or an existing wallet seed. Several networks share the `tb1z` prefix. The CLI uses the public SHRINCSnet Electrum server for balances, transaction data and broadcast.

## Run the wallet

With Rust and Cargo installed, run these commands from the repository root.

```sh
cargo build --locked --bins --examples
cargo run --locked
```

Choose **1** to create a wallet or **2** to open one. You can also pass `new` or `open` directly. SHRINCS on SHRINCSnet is the default. The existing `.shrincs-wallet-v1.age` file still works with `cargo run -- open`. Keep the encrypted file and its passphrase private. Get test sats for the default scheme from the [faucet](https://faucet.shrincsnet.com/).

### Hybrid wallets and payments

```sh
cargo run -- new --scheme shrincs-p521
cargo run -- open --scheme shrincs-p521
```

Both commands query SHRINCSnet Electrum for confirmed and pending balances and unspent outputs. Run `open --scheme shrincs-p521` again from the same wallet directory to refresh after a faucet payment.

Both spending paths require SHRINCS and P-521. The CLI encrypts both seeds together in `.shrincs-wallet-hybrid-v1.age` in the current directory. Both SHRINCS and SHRINCS + P-521 payments have confirmed on SHRINCSnet. Hybrid support remains experimental.

Preparation and signing detect the encrypted wallet in the current directory. If both wallet types exist, pass `--scheme` to those two commands. Broadcast detects the scheme from the verified spending script in `signed.psbt` without opening a wallet. An explicit `--scheme` must match that script. Run `cargo test --locked --example sign` for a synthetic offline check. Waystone remains disabled.

To create a second wallet, run the binary from a separate directory.

```sh
mkdir wallet-b
(cd wallet-b && ../target/debug/shrincs-wallet)
```

## Make a test payment

The examples support one confirmed input and one payment in whole sats. At 2 sat/vB the fee is 3,210 sats for SHRINCS or 3,310 sats for SHRINCS + P-521. Change returns to the sender's address. Each wallet uses one address with two identical spending paths. Both paths enforce the selected scheme.

1. Set `RECEIVER` to the recipient’s SHRINCSnet P2MR address. Run from the sender’s wallet directory and enter the passphrase to derive the sender locally. If both wallet types exist there, specify `--scheme shrincs` or `--scheme shrincs-p521`. This creates `unsigned.psbt` without signing or broadcasting.

   ```sh
   cargo run --locked --example prepare -- --to "$RECEIVER" --amount 10000
   ```

2. Inspect the PSBT locally. Check the funding outpoint, recipient, amount, fee and change. After review, save the two values printed by `prepare`. Use `PSBT SHA-256` for signing and `TXID` for broadcasting. The transaction ID is available before signing because these inputs carry signatures in the witness.

3. Set `REVIEWED_SHA256` to that file hash. The offline signer verifies the signature before writing `signed.psbt`. Anyone with that file can broadcast the payment.

   ```sh
   cargo run --locked --offline --example sign -- "$REVIEWED_SHA256"
   ```

4. Only when ready to send, set `REVIEWED_TXID` to the transaction ID, which differs from the file hash. This command broadcasts the payment.

   ```sh
   cargo run --locked --example broadcast -- "$REVIEWED_TXID"
   ```

Run Wallet B again to check the incoming output. The examples refuse to overwrite PSBT files. Move previous files to private storage before repeating the exercise.
