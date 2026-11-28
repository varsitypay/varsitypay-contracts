#![no_std]
use soroban_sdk::{contract, contractimpl, contracttype, token, Address, Env};

// VarsityPay food-order escrow (Soroban, Stellar testnet).
//
// One escrow per food order. The buyer funds it in a SEP-41 token
// (testnet USDC via its Stellar Asset Contract). The money sits in
// this contract until the buyer confirms delivery, then it goes to
// the vendor. If the order is cancelled, or the admin refunds it
// because it was not delivered, the money goes back to the buyer.
// A funded order can only leave the Funded state once, so a
// double-release is impossible by construction.

pub const STATUS_FUNDED: u32 = 0;
pub const STATUS_RELEASED: u32 = 1;
pub const STATUS_REFUNDED: u32 = 2;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Order {
    pub buyer: Address,
    pub vendor: Address,
    pub amount: i128,
    pub status: u32,
}

#[contracttype]
pub enum DataKey {
    Token,
    Admin,
}

#[contract]
pub struct EscrowContract;

fn token_client(env: &Env) -> token::Client<'_> {
    let token: Address = env
        .storage()
        .instance()
        .get(&DataKey::Token)
        .expect("contract not initialized");
    token::Client::new(env, &token)
}

fn admin(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .expect("contract not initialized")
}

fn load_order(env: &Env, order_id: u64) -> Order {
    env.storage()
        .persistent()
        .get(&order_id)
        .expect("order not found")
}

fn save_order(env: &Env, order_id: u64, order: &Order) {
    env.storage().persistent().set(&order_id, order);
}

#[contractimpl]
impl EscrowContract {
    /// Set the token and the admin. Can only run once.
    pub fn init(env: Env, token: Address, admin: Address) {
        if env.storage().instance().has(&DataKey::Token) {
            panic!("already initialized");
        }
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::Admin, &admin);
    }

    /// Buyer creates and funds an order escrow in one call.
    /// `amount` is in the token's smallest units (7 decimals for USDC:
    /// 10 USDC = 100_000_000).
    pub fn create_order(env: Env, order_id: u64, buyer: Address, vendor: Address, amount: i128) {
        buyer.require_auth();
        if amount <= 0 {
            panic!("amount must be positive");
        }
        if env.storage().persistent().has(&order_id) {
            panic!("order already exists");
        }
        let contract = env.current_contract_address();
        // Buyer has authorised this call, so the token moves buyer -> contract.
        // No separate allowance step is needed.
        token_client(&env).transfer(&buyer, &contract, &amount);
        save_order(
            &env,
            order_id,
            &Order {
                buyer,
                vendor,
                amount,
                status: STATUS_FUNDED,
            },
        );
    }

    /// Buyer confirms delivery. Money goes to the vendor.
    /// Only the buyer can call this, and only while Funded.
    pub fn confirm_delivery(env: Env, order_id: u64) {
        let mut order = load_order(&env, order_id);
        if order.status != STATUS_FUNDED {
            panic!("order is not funded");
        }
        order.buyer.require_auth();
        let contract = env.current_contract_address();
        token_client(&env).transfer(&contract, &order.vendor, &order.amount);
        order.status = STATUS_RELEASED;
        save_order(&env, order_id, &order);
    }

    /// Buyer cancels before delivery. Money goes back to the buyer.
    pub fn cancel_order(env: Env, order_id: u64) {
        let mut order = load_order(&env, order_id);
        if order.status != STATUS_FUNDED {
            panic!("order is not funded");
        }
        order.buyer.require_auth();
        let contract = env.current_contract_address();
        token_client(&env).transfer(&contract, &order.buyer, &order.amount);
        order.status = STATUS_REFUNDED;
        save_order(&env, order_id, &order);
    }

    /// Admin refunds a funded order that was not delivered.
    /// Only the admin set at init can call this.
    pub fn refund_order(env: Env, order_id: u64) {
        let mut order = load_order(&env, order_id);
        if order.status != STATUS_FUNDED {
            panic!("order is not funded");
        }
        admin(&env).require_auth();
        let contract = env.current_contract_address();
        token_client(&env).transfer(&contract, &order.buyer, &order.amount);
        order.status = STATUS_REFUNDED;
        save_order(&env, order_id, &order);
    }

    pub fn get_order(env: Env, order_id: u64) -> Order {
        load_order(&env, order_id)
    }
}

mod test;
