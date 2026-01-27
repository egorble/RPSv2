use leaderboard_app::PlayerStats;
use linera_sdk::views::{linera_views, MapView, RootView, ViewStorageContext};

#[derive(RootView)]
#[view(context = ViewStorageContext)]
pub struct LeaderboardState {
    /// Map from chain_id to PlayerStats
    pub player_stats: MapView<String, PlayerStats>,
}
