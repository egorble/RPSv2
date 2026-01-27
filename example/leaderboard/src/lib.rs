use async_graphql::{Request, Response, SimpleObject};
use linera_sdk::linera_base_types::{ChainId, ContractAbi, ServiceAbi};
use serde::{Deserialize, Serialize};

pub struct LeaderboardAbi;

impl ContractAbi for LeaderboardAbi {
    type Operation = Operation;
    type Response = ();
}

impl ServiceAbi for LeaderboardAbi {
    type Query = Request;
    type QueryResponse = Response;
}

/// Operations that can be performed on the leaderboard contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Operation {
    /// Record the result of a completed game (called locally on leaderboard chain).
    RecordGameResult {
        winner_chain_id: String,
        loser_chain_id: String,
    },
}

/// Cross-chain messages that can be sent to the leaderboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LeaderboardMessage {
    /// Game result sent from battleship app on another chain.
    GameResult {
        winner_chain_id: String,
        loser_chain_id: String,
    },
}

/// Statistics for a single player.
#[derive(Debug, Clone, Default, Serialize, Deserialize, SimpleObject)]
#[graphql(rename_fields = "camelCase")]
pub struct PlayerStats {
    pub chain_id: String,
    pub wins: u64,
    pub losses: u64,
    pub total_games: u64,
}

impl PlayerStats {
    pub fn new(chain_id: String) -> Self {
        PlayerStats {
            chain_id,
            wins: 0,
            losses: 0,
            total_games: 0,
        }
    }

    pub fn record_win(&mut self) {
        self.wins += 1;
        self.total_games += 1;
    }

    pub fn record_loss(&mut self) {
        self.losses += 1;
        self.total_games += 1;
    }
}
