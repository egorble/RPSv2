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
        let schema = Schema::build(
            QueryRoot {
                state: self.state.clone(),
            },
            EmptyMutation,
            EmptySubscription,
        )
        .finish();
        schema.execute(request).await
    }
}

struct QueryRoot {
    state: Arc<LeaderboardState>,
}

#[async_graphql::Object]
impl QueryRoot {
    async fn player_stats(&self, chain_id: String) -> Option<state::PlayerStats> {
        self.state.stats.get(&chain_id).await.unwrap_or(None)
    }
}
