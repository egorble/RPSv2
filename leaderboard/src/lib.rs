use async_graphql::{Request, Response};
use linera_sdk::linera_base_types::{ChainId, ContractAbi, ServiceAbi, AccountOwner};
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

#[derive(Debug, Clone, Deserialize, Serialize, async_graphql::InputObject)]
pub struct GameResult {
    pub winner_chain_id: Option<String>,
    pub winner_name: Option<String>,
    pub loser_chain_id: Option<String>,
    pub loser_name: Option<String>,
    pub is_draw: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub enum Operation {
    SubmitResult { result: GameResult },
}
