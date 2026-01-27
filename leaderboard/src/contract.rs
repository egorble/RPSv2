#![cfg_attr(target_arch = "wasm32", no_main)]

mod state;

use linera_sdk::{
    linera_base_types::WithContractAbi,
    views::{View, RootView},
    Contract, ContractRuntime,
};
use leaderboard::{LeaderboardAbi, Operation};
use state::LeaderboardState;

pub struct LeaderboardContract {
    state: LeaderboardState,
    runtime: ContractRuntime<Self>,
}

linera_sdk::contract!(LeaderboardContract);

impl WithContractAbi for LeaderboardContract {
    type Abi = LeaderboardAbi;
}

impl Contract for LeaderboardContract {
    type Message = ();
    type InstantiationArgument = ();
    type Parameters = ();
    type EventValue = ();

    async fn load(runtime: ContractRuntime<Self>) -> Self {
        let state = LeaderboardState::load(runtime.root_view_storage_context())
            .await
            .expect("Failed to load state");
        LeaderboardContract { state, runtime }
    }

    async fn instantiate(&mut self, _argument: ()) {
        // No init logic needed
    }

    async fn execute_operation(&mut self, operation: Operation) -> (){
        match operation {
            Operation::SubmitResult { result } => {
                // Update winner
                if let Some(winner_chain) = result.winner_chain_id {
                    let mut stats = self.state.stats.get(&winner_chain).await.unwrap_or_default().unwrap_or_default();
                    if stats.chain_id.is_empty() {
                         stats.chain_id = winner_chain.clone();
                    }
                    if result.winner_name.is_some() {
                        stats.name = result.winner_name.unwrap();
                    }
                    if result.is_draw {
                        stats.draws += 1;
                    } else {
                        stats.wins += 1;
                    }
                    stats.games_played += 1;
                    self.state.stats.insert(&winner_chain, stats).expect("Failed to insert winner stats");
                }

                // Update loser
                if let Some(loser_chain) = result.loser_chain_id {
                    let mut stats = self.state.stats.get(&loser_chain).await.unwrap_or_default().unwrap_or_default();
                    if stats.chain_id.is_empty() {
                         stats.chain_id = loser_chain.clone();
                    }
                    if result.loser_name.is_some() {
                        stats.name = result.loser_name.unwrap();
                    }
                    if result.is_draw {
                        stats.draws += 1;
                    } else {
                        stats.losses += 1;
                    }
                    stats.games_played += 1;
                    self.state.stats.insert(&loser_chain, stats).expect("Failed to insert loser stats");
                }
            }
        }
    }

    async fn execute_message(&mut self, _message: ()) {
    }

    async fn store(mut self) {
        self.state.save().await.expect("Failed to save state");
    }
}
