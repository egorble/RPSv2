#![cfg_attr(target_arch = "wasm32", no_main)]

mod state;

use leaderboard_app::{LeaderboardAbi, LeaderboardMessage, Operation, PlayerStats};
use linera_sdk::{
    linera_base_types::WithContractAbi,
    views::{RootView, View},
    Contract, ContractRuntime,
};

use self::state::LeaderboardState;

linera_sdk::contract!(LeaderboardContract);

pub struct LeaderboardContract {
    state: LeaderboardState,
    runtime: ContractRuntime<Self>,
}

impl WithContractAbi for LeaderboardContract {
    type Abi = LeaderboardAbi;
}

impl LeaderboardContract {
    async fn record_game_result(&mut self, winner_chain_id: String, loser_chain_id: String) {
        // Update winner stats
        let winner_stats = self
            .state
            .player_stats
            .get(&winner_chain_id)
            .await
            .expect("Failed to read winner stats");
        
        let mut winner = winner_stats.unwrap_or_else(|| PlayerStats::new(winner_chain_id.clone()));
        winner.record_win();
        self.state
            .player_stats
            .insert(&winner_chain_id, winner)
            .expect("Failed to update winner stats");

        // Update loser stats
        let loser_stats = self
            .state
            .player_stats
            .get(&loser_chain_id)
            .await
            .expect("Failed to read loser stats");
        
        let mut loser = loser_stats.unwrap_or_else(|| PlayerStats::new(loser_chain_id.clone()));
        loser.record_loss();
        self.state
            .player_stats
            .insert(&loser_chain_id, loser)
            .expect("Failed to update loser stats");
    }
}

impl Contract for LeaderboardContract {
    type Message = LeaderboardMessage;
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
        // No initialization needed
    }

    async fn execute_operation(&mut self, operation: Operation) -> () {
        match operation {
            Operation::RecordGameResult {
                winner_chain_id,
                loser_chain_id,
            } => {
                self.record_game_result(winner_chain_id, loser_chain_id).await;
            }
        }
    }

    async fn execute_message(&mut self, message: LeaderboardMessage) {
        match message {
            LeaderboardMessage::GameResult {
                winner_chain_id,
                loser_chain_id,
            } => {
                // Process game result received via cross-chain message
                self.record_game_result(winner_chain_id, loser_chain_id).await;
            }
        }
    }

    async fn store(mut self) {
        self.state.save().await.expect("Failed to save state");
    }
}
