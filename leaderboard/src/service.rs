#![cfg_attr(target_arch = "wasm32", no_main)]

mod state;

use std::sync::Arc;

use async_graphql::{EmptyMutation, EmptySubscription, Schema};
use linera_sdk::{
    linera_base_types::WithServiceAbi,
    views::View,
    Service, ServiceRuntime,
};
use leaderboard::LeaderboardAbi;
use state::LeaderboardState;

pub struct LeaderboardService {
    state: Arc<LeaderboardState>,
    runtime: ServiceRuntime<Self>,
}

linera_sdk::service!(LeaderboardService);

impl WithServiceAbi for LeaderboardService {
    type Abi = LeaderboardAbi;
}

impl Service for LeaderboardService {
    type Parameters = ();

    async fn new(runtime: ServiceRuntime<Self>) -> Self {
        let state = LeaderboardState::load(runtime.root_view_storage_context())
            .await
            .expect("Failed to load state");
        LeaderboardService {
            state: Arc::new(state),
            runtime,
        }
    }

    async fn handle_query(&self, request: async_graphql::Request) -> async_graphql::Response {
        let mut all_players: Vec<state::PlayerStats> = Vec::new();
        self.state
            .stats
            .for_each_index_value(|chain_id, stats| {
                let mut stats = stats.into_owned();
                if stats.chain_id.is_empty() {
                    stats.chain_id = chain_id;
                }
                all_players.push(stats);
                Ok(())
            })
            .await
            .expect("Failed to iterate player stats");

        let schema = Schema::build(
            QueryRoot { all_players },
            EmptyMutation,
            EmptySubscription,
        )
        .finish();
        schema.execute(request).await
    }
}

struct QueryRoot {
    all_players: Vec<state::PlayerStats>,
}

#[async_graphql::Object]
impl QueryRoot {
    async fn player_stats(&self, chain_id: String) -> Option<state::PlayerStats> {
        self.all_players.iter().find(|p| p.chain_id == chain_id).cloned()
    }

    async fn leaderboard(&self, limit: Option<usize>) -> Vec<state::PlayerStats> {
        let mut players = self.all_players.clone();
        players.sort_by(|a, b| b.wins.cmp(&a.wins));
        if let Some(limit) = limit {
            if limit < players.len() {
                players.truncate(limit);
            }
        }
        players
    }
}
