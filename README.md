# SHRINCS wallet prototype

A Rust CLI for receiving P2MR outputs and making stateless SHRINCS payments on [SHRINCSnet](https://shrincsnet.com/), a custom Bitcoin Signet. It uses experimental forks of [BDK](https://github.com/shrincsnet/bdk-dev/tree/feat/p2mr) and [Miniscript](https://github.com/shrincsnet/rust-miniscript-dev/tree/p2mr).

**Test coins only.** This prototype is unaudited. Never use real funds or an existing wallet seed. Several networks share the `tb1z` prefix. The CLI uses the public SHRINCSnet Electrum server for balances, transaction data and broadcast.

## Code map

Start in `src/main.rs` for protocol selection. Each protocol determines which signature schemes and commands it supports.

```text
src/
  main.rs             CLI entry point
  lib.rs              Shared exports used by the examples
  cli.rs              Argument parsing and protocol selection
  storage.rs          Encrypted seed creation and unlocking
  payment.rs          Shared unsigned PSBT construction
  shrincsnet/
    mod.rs            Wallet commands and Electrum connection
    scheme.rs         SHRINCS and SHRINCS + P-521 keys and descriptors
    payment.rs        Fee estimates and finalized transaction checks
  waystone/
    mod.rs            Offline command routing
    wallet.rs         SHRINCS keys and experimental regtest addresses
    check.rs          SHRINCS and SHRINCS + secp256k1 signature checks
    prepare.rs        Demo and file-based funding for unsigned PSBTs
examples/             SHRINCSnet prepare, sign and broadcast commands
```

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

Preparation and signing detect the encrypted wallet in the current directory. If both wallet types exist, pass `--scheme` to those two commands. Broadcast detects the scheme from the verified spending script in `signed.psbt` without opening a wallet. An explicit `--scheme` must match that script. Run `cargo test --locked --example sign` for a synthetic offline check.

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

## Waystone offline checks

The [Waystone proposal](https://delvingbitcoin.org/t/waystone-bitcoin-cryptography-upgrade-proposal/3789) changes the earlier SHRINCSnet design. Run these checks with disposable keys and a synthetic message.

```sh
cargo run --locked --offline -- --protocol waystone check
cargo run --locked --offline -- --protocol waystone check --scheme shrincs-secp256k1
```

The hybrid check verifies a BIP340 signature and includes it in the message signed by stateless SHRINCS. Both checks reject a one-byte change. The message format and context are local test choices. Passing these checks establishes no compatibility with a consensus implementation.

The proposal describes 131-byte P-521 signatures. Our pinned SHRINCSnet fork uses 132 bytes. Waystone payments stay disabled pending a compatible specification and test vectors. The default protocol remains SHRINCSnet.

### Experimental address preview

```sh
cargo run --locked --offline -- --protocol waystone preview --scheme shrincs
```

**Do not fund this address.** Each run discards the key and prints a fresh regtest address without opening a wallet or contacting a node. The preview uses one P2MR leaf with provisional SHRINCSnet values (leaf version `0xc2`, key prefix `0x01`). This tests encoding only. Waystone compatibility and spendability are unverified.

### Persistent Waystone wallet (offline)

```sh
cargo run --locked --offline -- --protocol waystone new
cargo run --locked --offline -- --protocol waystone open
```

Run both commands in the same directory. `new` saves a fresh SHRINCS seed encrypted with your passphrase in `.shrincs-wallet-waystone-v1.age` and refuses to overwrite it. `open` regenerates the same experimental regtest address. Keep the file and passphrase private. **Do not fund this address.**

### Prepare an unsigned Waystone PSBT

From the sender's directory, use the recipient's experimental regtest P2MR address.

```sh
cargo run --locked --offline -- --protocol waystone prepare demo --to <bcrt1z-address> --amount 10000
```

`demo` uses a synthetic 100,000-sat input. Replace `demo` with a file path containing a raw funding transaction in hex to select its single output paying this wallet. Offline preparation cannot check confirmation or whether the output is still unspent. The fee is a provisional 3,194 sats. Change returns to the sender. Move `waystone-unsigned.psbt` before repeating. No signing or broadcast.
