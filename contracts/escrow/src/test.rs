#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, MockAuth, MockAuthInvoke},
    token::{StellarAssetClient, TokenClient},
    Address, Env, IntoVal, Val, Vec,
};

const AMOUNT: i128 = 100_000_000; // 10 USDC at 7 decimals

struct Setup {
    env: Env,
    client: EscrowContractClient<'static>,
    token: Address,
    admin: Address,
    buyer: Address,
    vendor: Address,
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin.clone());
    let token = sac.address();
    let contract_id = env.register(EscrowContract, ());
    let client = EscrowContractClient::new(&env, &contract_id);
    let buyer = Address::generate(&env);
    let vendor = Address::generate(&env);
    StellarAssetClient::new(&env, &token).mint(&buyer, &1_000_000_000); // 100 USDC
    client.init(&token, &admin);
    Setup {
        env,
        client,
        token,
        admin,
        buyer,
        vendor,
    }
}

fn balance(env: &Env, token: &Address, who: &Address) -> i128 {
    TokenClient::new(env, token).balance(who)
}

#[test]
fn happy_path_release_to_vendor() {
    let s = setup();
    s.client.create_order(&1, &s.buyer, &s.vendor, &AMOUNT);
    assert_eq!(balance(&s.env, &s.token, &s.buyer), 1_000_000_000 - AMOUNT);
    assert_eq!(s.client.get_order(&1).status, STATUS_FUNDED);

    s.client.confirm_delivery(&1);
    assert_eq!(balance(&s.env, &s.token, &s.vendor), AMOUNT);
    assert_eq!(s.client.get_order(&1).status, STATUS_RELEASED);
}

#[test]
fn cancel_refunds_buyer() {
    let s = setup();
    s.client.create_order(&2, &s.buyer, &s.vendor, &AMOUNT);
    s.client.cancel_order(&2);
    assert_eq!(balance(&s.env, &s.token, &s.buyer), 1_000_000_000);
    assert_eq!(s.client.get_order(&2).status, STATUS_REFUNDED);
}

#[test]
fn admin_refund_for_undelivered_order() {
    let s = setup();
    s.client.create_order(&3, &s.buyer, &s.vendor, &AMOUNT);
    s.client.refund_order(&3);
    assert_eq!(balance(&s.env, &s.token, &s.buyer), 1_000_000_000);
    assert_eq!(s.client.get_order(&3).status, STATUS_REFUNDED);
}

#[test]
fn double_release_blocked() {
    let s = setup();
    s.client.create_order(&4, &s.buyer, &s.vendor, &AMOUNT);
    s.client.confirm_delivery(&4);
    // Second release must fail: status is no longer Funded.
    let res = s.client.try_confirm_delivery(&4);
    assert!(res.is_err());
    assert_eq!(balance(&s.env, &s.token, &s.vendor), AMOUNT);
    assert_eq!(s.client.get_order(&4).status, STATUS_RELEASED);
}

#[test]
fn double_refund_blocked() {
    let s = setup();
    s.client.create_order(&5, &s.buyer, &s.vendor, &AMOUNT);
    s.client.cancel_order(&5);
    let res = s.client.try_cancel_order(&5);
    assert!(res.is_err());
    assert_eq!(balance(&s.env, &s.token, &s.buyer), 1_000_000_000);
}

#[test]
fn wrong_caller_cannot_confirm_delivery() {
    // Fund order 1 with all auths mocked, then switch the auth list so
    // ONLY the vendor is authorised for confirm_delivery. The contract
    // calls buyer.require_auth(), so the call must fail: the vendor
    // cannot spend the buyer's signature.
    let s = setup();
    s.client.create_order(&1, &s.buyer, &s.vendor, &AMOUNT);

    let contract_id = s.client.address.clone();
    let args: Vec<Val> = Vec::from_array(&s.env, [1u64.into_val(&s.env)]);
    let invoke = MockAuthInvoke {
        contract: &contract_id,
        fn_name: "confirm_delivery",
        args,
        sub_invokes: &[],
    };
    let auth = MockAuth {
        address: &s.vendor,
        invoke: &invoke,
    };
    s.env.mock_auths(&[auth]);

    let res = s.client.try_confirm_delivery(&1);
    assert!(res.is_err());
    assert_eq!(s.client.get_order(&1).status, STATUS_FUNDED);
    assert_eq!(balance(&s.env, &s.token, &s.vendor), 0);
}

#[test]
fn duplicate_order_blocked() {
    let s = setup();
    s.client.create_order(&7, &s.buyer, &s.vendor, &AMOUNT);
    let res = s.client.try_create_order(&7, &s.buyer, &s.vendor, &AMOUNT);
    assert!(res.is_err());
}

#[test]
fn zero_amount_blocked() {
    let s = setup();
    let res = s.client.try_create_order(&8, &s.buyer, &s.vendor, &0);
    assert!(res.is_err());
}
