# VarsityPay Contracts — Phase 1: Food-Order Escrow

Phase 1 of the VarsityPay core, contracts first. One repo at a time:
contracts, then api, then web. This folder is the `varsitypay-contracts`
repo content. Do NOT push to GitHub from here — the GitHub token expired
after 25 Nov 2026, a fresh one comes after 29 Nov.

## What it is

A Soroban smart contract that holds a food order's payment in escrow
on Stellar testnet until the buyer confirms delivery.

- Buyer creates an order and funds it in one call.
- Buyer confirms delivery → money goes to the vendor.
- Buyer cancels, or the admin refunds an undelivered order → money
  goes back to the buyer.
- A funded order can only leave the Funded state once, so a
  double-release is impossible. Only the buyer can confirm/cancel,
  only the admin can refund.

Functions: `init`, `create_order`, `confirm_delivery`, `cancel_order`,
`refund_order`, `get_order`. Status: 0 = Funded, 1 = Released,
2 = Refunded. Amounts are in the token's smallest units
(7 decimals for USDC: 10 USDC = 100_000_000).

## Live deployment (Stellar testnet, 28 Nov 2026)

- Escrow contract: `CCAUF75IDUZRKZNJATBL3AYPIT3C5JXXB3NH4NMXAUZYYXFZTXVLQSKK`
  - Explorer: https://stellar.expert/explorer/testnet/contract/CCAUF75IDUZRKZNJATBL3AYPIT3C5JXXB3NH4NMXAUZYYXFZTXVLQSKK
  - Lab: https://lab.stellar.org/r/testnet/contract/CCAUF75IDUZRKZNJATBL3AYPIT3C5JXXB3NH4NMXAUZYYXFZTXVLQSKK
  - WASM hash: `0db5167da14227dcb9e776a7b8d9e8ced42aa43ceb8288ee90c0d3c556d20d4a`
  - WASM: 3,707 bytes, `varsitypay_escrow.wasm` in this folder.
  - Upload tx: `f0e2381d0debd9bbb395871d0a2b6db45067609b0d183b7a4bc8e6c14e99a60d`
  - Deploy tx: `20bce90be1f2274d9ae057bd28dfde0630b0bc511705e2f0cf4d07b58a722d4b`
  - Init tx: `c26a5287da7fd170a7474983231a3e2797ffb504a93329bc104370a556216bff`
- Test USDC token contract (Stellar Asset Contract):
  `CC2TKN3UYLICLVYJ7HB5NGT4A6VKXF7DSVYBGSCKH23TWVZWMSUI5YU4`
  - Deploy tx: `2bb0e65d806a58be67e135e3ef40f262f79ba69a7babce697df1e33e270847f0`
  - Issuer (test account `vp-admin`):
    `GBKMYWBULK5WVQ6VUNOYHYRZLHN2AKW7BOZZUZQ6OKSUILLRKJRMKRDM`
  - This is a TEST asset, code USDC, issued by the test deployer
    account for testing only. It is NOT Circle USDC and has no
    mainnet value. The escrow contract takes any SEP-41 token
    address at `init`, so swapping in real USDC later is a
    config change, not a code change.
- Test accounts (public keys only, testnet, no real value):
  - Admin / issuer: `GBKMYWBULK5WVQ6VUNOYHYRZLHN2AKW7BOZZUZQ6OKSUILLRKJRMKRDM`
  - Buyer: `GDIQGWWUGKFRHU4C7SLONQIE6NDD43CVDR6JLRN4JEZKNR6RX3I2HEEH`
  - Vendor: `GDXPOU3QWTNIXFL5ICJDPW5PB3WZJSJCUFI4VAJNIBRRHH347WFIJOXT`
  - Each funded with 10,000 test XLM from Friendbot. Secrets live
    in `.stellar-testnet/` — never commit that folder, never use
    those keys on mainnet.

## Live test transactions (all on testnet, 28 Nov 2026)

| # | Test | Result | Tx |
|---|------|--------|----|
| 101 | Happy path: create 10 USDC, buyer confirms delivery | Vendor received 10 USDC, status 1 Released | create `f53a7f84e919726bf0df980cfa063da68cef27f16bc690fb3946213f70071ae0`, release `6cfef99c2e62910e481fc167dba3ad554e0abea5d3d524efa766b13a4b9ddb8a` |
| 102 | Cancel: create 5 USDC, buyer cancels | Buyer refunded 5 USDC, status 2 Refunded | create `f710d20b0064ae48008d704a77b593122cba596284b829fee92698d213fdfd7d`, cancel `d7a12f513b3ba05b77c26680ecf28b5a733df7fb6bd879cb6d68afe21abd3dec` |
| 103 | Admin refund: create 5 USDC, admin refunds (not delivered) | Buyer refunded 5 USDC, status 2 Refunded | create `5d9117e4e98fb573046fe996f9752ddf801a4c5367fd6b1969d208e30dd8b057`, refund `bc83f69f34d4d35aa9071ce3b0aef8b990330208872fc9f6e72834963ae4b935` |
| 101 again | Double-release: confirm delivery on released order 101 | BLOCKED, simulation failed, no tx, no funds moved | no tx |
| 105 | Wrong caller: vendor tries to confirm delivery | BLOCKED, CLI refused: missing signing key for the buyer, vendor cannot sign as buyer | no tx; order 105 then cancelled by buyer, tx `f00ff05c1188635d0869422f85eabde4f9ce33aead6a160713cd8ab0a78a7041`, status 2 |

Final balances reconcile exactly: buyer 90.00001 test USDC
(started 100.00001, paid 10 to the vendor, the rest refunded),
vendor 10.00000 test USDC, escrow contract 0 test USDC.

Two things found while testing, both fixed in the flow, not hidden:
1. The vendor needs a USDC trustline before the escrow can pay
   them — the first confirm_delivery failed with Contract #13
   until the vendor trustline was added. The api (Phase 2) must
   make sure a vendor has a trustline before an order is created.
2. The stellar CLI treats classic payment `--amount` as stroops,
   so `--amount 100` sent 0.00001 USDC. Test USDC was issued with
   stroop amounts (100 USDC = 1,000,000,000).

## Unit tests (host, not on-chain)

```
cargo test -p varsitypay-escrow
```

Result: **8 passed, 0 failed** (28 Nov 2026).

1. happy_path_release_to_vendor
2. cancel_refunds_buyer
3. admin_refund_for_undelivered_order
4. double_release_blocked
5. double_refund_blocked
6. wrong_caller_cannot_confirm_delivery
7. duplicate_order_blocked
8. zero_amount_blocked

## Build

Rust 1.91+ required (soroban-sdk 29 needs it; this sandbox was
upgraded from 1.88 to 1.100.1). Stellar CLI 30.0.1.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
stellar contract build
# -> target/wasm32v1-none/release/varsitypay_escrow.wasm
```

## Deploy again (testnet)

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cd <this folder>
stellar contract deploy \
  --wasm target/wasm32v1-none/release/varsitypay_escrow.wasm \
  --source-account <identity> --network testnet --alias escrow
stellar contract invoke --id escrow --source-account <identity> \
  --network testnet -- \
  init --token <USDC_SAC_ADDRESS> --admin <ADMIN_ADDRESS>
```

Note for this sandbox: the stellar CLI ignores the egress proxy
and tries a direct connection, which fails. The workaround used
for the live deployment is `scripts/rpc-forwarder.py`, a local
forwarder on 127.0.0.1:8765 that relays RPC calls through curl.
Run it, then add `--rpc-url http://127.0.0.1:8765 --network-passphrase
"Test SDF Network ; September 2015"` to the deploy/invoke commands.
On a normal machine with direct internet, no forwarder is needed.

## Files

- `contracts/escrow/src/lib.rs` — the escrow contract
- `contracts/escrow/src/test.rs` — 8 unit tests
- `varsitypay_escrow.wasm` — built WASM, hash above
- `scripts/rpc-forwarder.py` — local RPC forwarder (sandbox workaround)
- `.stellar-testnet/` — test identities, gitignored, never commit
- `Cargo.toml`, `Cargo.lock`, `AGENTS.md`
