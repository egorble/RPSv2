use linera_sdk::views::{linera_views, MapView, RootView, ViewStorageContext};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize, async_graphql::SimpleObject)]
#[graphql(rename_fields = "camelCase")]
pub struct PlayerStats {
    pub chain_id: String,
    pub name: String,
    pub wins: u64,
    pub losses: u64,
    pub draws: u64,
    pub games_played: u64,
}

#[derive(RootView)]
#[view(context = ViewStorageContext)]
pub struct LeaderboardState {
    pub stats: MapView<String, PlayerStats>, // Keyed by Chain ID
}
