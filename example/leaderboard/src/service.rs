#![cfg_attr(target_arch = "wasm32", no_main)]

mod state;

use std::sync::Arc;

use async_graphql::{EmptySubscription, Object, Request, Response, Schema};
use leaderboard_app::{LeaderboardAbi, PlayerStats};
use linera_sdk::{
    linera_base_types::WithServiceAbi,
    views::View,
    Service, ServiceRuntime,
};

use self::state::LeaderboardState;

linera_sdk::service!(LeaderboardService);

pub struct LeaderboardService {
    state: LeaderboardState,
    runtime: Arc<ServiceRuntime<Self>>,
}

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
            state,
            runtime: Arc::new(runtime),
        }
    }

    async fn handle_query(&self, request: Request) -> Response {
        // Collect all player stats upfront to avoid lifetime issues
        let mut all_players: Vec<PlayerStats> = Vec::new();
        self.state
            .player_stats
            .for_each_index_value(|_chain_id, stats| {
                all_players.push(stats.into_owned());
                Ok(())
            })
            .await
            .expect("Failed to iterate player stats");

        let schema = Schema::build(
            QueryRoot {
                all_players,
            },
            MutationRoot,
            EmptySubscription,
        )
        .finish();
        schema.execute(request).await
    }
}

struct QueryRoot {
    all_players: Vec<PlayerStats>,
}

#[Object]
impl QueryRoot {
    /// Get stats for a specific player by chain ID
    async fn get_player_stats(&self, chain_id: String) -> Option<PlayerStats> {
        self.all_players
            .iter()
            .find(|p| p.chain_id == chain_id)
            .cloned()
    }

    /// Get all players with their stats
    async fn get_all_players(&self) -> Vec<PlayerStats> {
        self.all_players.clone()
    }

    /// Get leaderboard sorted by wins (top players first)
    async fn get_leaderboard(&self, limit: Option<i32>) -> Vec<PlayerStats> {
        let mut players = self.all_players.clone();
        
        // Sort by wins descending
        players.sort_by(|a, b| b.wins.cmp(&a.wins));
        
        // Apply limit if specified
        if let Some(limit) = limit {
            players.truncate(limit as usize);
        }
        
        players
    }

    /// Get total number of unique games played
    async fn get_total_games_count(&self) -> u64 {
        let total: u64 = self.all_players.iter().map(|p| p.total_games).sum();
        // Each game involves 2 players, so divide by 2
        total / 2
    }

    /// Get total number of players
    async fn get_player_count(&self) -> i32 {
        self.all_players.len() as i32
    }
}

struct MutationRoot;

#[Object]
impl MutationRoot {
    /// Mutations are handled by the contract, not the service.
    async fn placeholder(&self) -> bool {
        false
    }
}
