#![cfg_attr(target_arch = "wasm32", no_main)]

mod state;

use battleship_game::{
    apply_attack, apply_sunk_padding, empty_enemy_view, set_enemy_view_cell, validate_and_build_board, BattleshipAbi,
    BattleshipParameters, CrossChainMessage, EnemyCell, GameState, MatchmakingPlayer, Operation, PlayerInfo, RevealInfo, Room, RoomStatus,
};
use linera_sdk::{
    linera_base_types::{ChainId, WithContractAbi},
    views::{RootView, View},
    Contract, ContractRuntime,
};

use self::state::BattleshipState;

linera_sdk::contract!(BattleshipContract);

pub struct BattleshipContract {
    state: BattleshipState,
    runtime: ContractRuntime<Self>,
}

impl WithContractAbi for BattleshipContract {
    type Abi = BattleshipAbi;
}

impl BattleshipContract {
    fn ensure_room_mut(&mut self) -> Room {
        self.state.room.get().clone().expect("Room not found")
    }

    fn set_room(&mut self, room: Room) {
        self.state.room.set(Some(room));
    }

    fn is_host(&mut self, room: &Room) -> bool {
        room.host_chain_id == self.runtime.chain_id().to_string()
    }

    fn find_enemy_chain_id(&mut self, room: &Room) -> Option<ChainId> {
        let self_chain = self.runtime.chain_id().to_string();
        room.players
            .iter()
            .find(|p| p.chain_id != self_chain)
            .and_then(|p| p.chain_id.parse().ok())
    }

    fn ensure_enemy_view_created(&mut self, enemy_chain_id: &str) {
        let already = self.state
            .enemy_view
            .get()
            .as_ref()
            .map(|_| true)
            .unwrap_or(false);
        if already {
            return;
        }
        if let Some(room) = self.state.room.get() {
            if room.players.iter().any(|p| p.chain_id == enemy_chain_id) {
                self.state.enemy_view.set(Some(empty_enemy_view(10)));
            }
        }
    }
}

impl Contract for BattleshipContract {
    type Message = CrossChainMessage;
    type InstantiationArgument = ();
    type Parameters = BattleshipParameters;
    type EventValue = ();

    async fn load(runtime: ContractRuntime<Self>) -> Self {
        let state = BattleshipState::load(runtime.root_view_storage_context())
            .await
            .expect("Failed to load state");
        BattleshipContract { state, runtime }
    }

    async fn instantiate(&mut self, _argument: ()) {
        self.state.room.set(None);
        self.state.board.set(None);
        self.state.enemy_view.set(None);
        self.state.subscribed_to_host.set(None);
        self.state.last_reveal.set(None);
        self.state.last_notification.set(None);
        self.state.matchmaking_queue.set(Vec::new());
    }

    async fn execute_operation(&mut self, operation: Operation) -> () {
        match operation {
            Operation::CreateRoom { host_name } => {
                let chain_id = self.runtime.chain_id().to_string();
                let room_id = self.runtime.system_time().micros().to_string();
                let room = Room {
                    room_id: room_id.clone(),
                    host_chain_id: chain_id.clone(),
                    status: RoomStatus::Active,
                    game_state: GameState::WaitingForPlayer,
                    players: vec![PlayerInfo {
                        chain_id: chain_id.clone(),
                        name: host_name,
                        board_submitted: false,
                    }],
                    current_attacker: None,
                    pending_attack: None,
                    winner_chain_id: None,
                };
                self.set_room(room.clone());
                self.state.last_reveal.set(None);
            }

            Operation::JoinRoom {
                host_chain_id,
                player_name,
            } => {
                let target_chain: ChainId = host_chain_id.parse().expect("Invalid host chain ID");
                let message = CrossChainMessage::JoinRequest {
                    player_chain_id: self.runtime.chain_id(),
                    player_name,
                };
                self.runtime.send_message(target_chain, message);
            }

            Operation::SearchPlayer {
                orchestrator_chain_id,
                leaderboard_chain_id,
                player_name,
            } => {
                let orchestrator: ChainId =
                    orchestrator_chain_id.parse().expect("Invalid orchestrator chain ID");
                let player_chain_id = self.runtime.chain_id();
                // Store leaderboard chain ID for later use when game ends
                self.state.leaderboard_chain_id.set(Some(leaderboard_chain_id));
                self.state
                    .last_notification
                    .set(Some("Matchmaking search started".to_string()));
                self.runtime.send_message(
                    orchestrator,
                    CrossChainMessage::MatchmakingEnqueue {
                        player_chain_id,
                        player_name,
                    },
                );
            }

            Operation::SubmitBoard { ships, air_defenses } => {
                let board = validate_and_build_board(10, &ships, &air_defenses).expect("Invalid board");
                self.state.board.set(Some(board));

                let mut room = self.ensure_room_mut();
                let self_chain = self.runtime.chain_id().to_string();
                if let Some(p) = room.players.iter_mut().find(|p| p.chain_id == self_chain) {
                    p.board_submitted = true;
                }
                self.set_room(room.clone());

                if self.is_host(&room) {
                    if let Some(enemy) = self.find_enemy_chain_id(&room) {
                        self.ensure_enemy_view_created(&enemy.to_string());
                        self.runtime.send_message(enemy, CrossChainMessage::RoomSync { room });
                    }
                } else if let Ok(host_chain) = room.host_chain_id.parse::<ChainId>() {
                    let player_chain_id = self.runtime.chain_id();
                    self.runtime.send_message(
                        host_chain,
                        CrossChainMessage::BoardSubmittedNotice {
                            player_chain_id,
                        },
                    );
                }
            }

            Operation::StartGame => {
                let mut room = self.ensure_room_mut();
                if !self.is_host(&room) {
                    panic!("Only host can start game");
                }
                if room.status != RoomStatus::Active {
                    panic!("Room not active");
                }
                if room.players.len() != 2 {
                    panic!("Need 2 players");
                }
                if !room.players.iter().all(|p| p.board_submitted) {
                    panic!("Both boards must be submitted");
                }
                let host_chain_id = self.runtime.chain_id();
                let sent_invites = self.state.sent_invitations.get().clone();
                for target in sent_invites {
                    if let Ok(target_chain) = target.parse::<ChainId>() {
                        self.runtime.send_message(
                            target_chain,
                            CrossChainMessage::RoomInvitationCancelled { host_chain_id },
                        );
                    }
                }
                self.state.sent_invitations.set(Vec::new());
                let host_chain = room.host_chain_id.clone();
                room.game_state = GameState::InGame;
                room.current_attacker = Some(host_chain.clone());
                room.pending_attack = None;
                self.set_room(room.clone());
                if let Some(enemy) = self.find_enemy_chain_id(&room) {
                    self.runtime.send_message(enemy, CrossChainMessage::RoomSync { room });
                }
            }

            Operation::Attack { row, col } => {
                let mut room = self.ensure_room_mut();
                if room.game_state != GameState::InGame {
                    panic!("Game not started");
                }
                let self_chain = self.runtime.chain_id().to_string();
                if room.current_attacker.as_deref() != Some(&self_chain) {
                    panic!("Not your turn");
                }
                if room.pending_attack.is_some() {
                    panic!("Pending attack not resolved");
                }

                if let Some(view) = self.state.enemy_view.get().clone() {
                    let idx = (row as usize) * (view.size as usize) + (col as usize);
                    if idx < view.cells.len() && view.cells[idx] != EnemyCell::Unknown {
                        panic!("Cell already revealed");
                    }
                }

                let enemy = self.find_enemy_chain_id(&room).expect("Enemy not found");
                room.pending_attack = Some(battleship_game::Coord { row, col });
                self.set_room(room.clone());
                self.state.last_reveal.set(None);

                let attacker_chain_id = self.runtime.chain_id();
                let message = CrossChainMessage::AttackRequest {
                    attacker_chain_id,
                    row,
                    col,
                };
                self.runtime.send_message(enemy, message);
            }

            Operation::HydrogenBombAttack { row, col } => {
                let mut room = self.ensure_room_mut();
                if room.game_state != GameState::InGame {
                    panic!("Game not started");
                }
                let self_chain = self.runtime.chain_id().to_string();
                if room.current_attacker.as_deref() != Some(&self_chain) {
                    panic!("Not your turn");
                }
                if room.pending_attack.is_some() {
                    panic!("Pending attack not resolved");
                }

                // Check if player has remaining bombs
                let mut board = self.state.board.get().clone().expect("Board not found");
                if board.remaining_bombs == 0 {
                    panic!("No hydrogen bombs remaining");
                }
                // Decrement bomb count
                board.remaining_bombs -= 1;
                self.state.board.set(Some(board));

                let enemy = self.find_enemy_chain_id(&room).expect("Enemy not found");
                room.pending_attack = Some(battleship_game::Coord { row, col });
                self.set_room(room.clone());
                self.state.last_reveal.set(None);

                let attacker_chain_id = self.runtime.chain_id();
                self.runtime.send_message(
                    enemy,
                    CrossChainMessage::HydrogenBombRequest {
                        attacker_chain_id,
                        center_row: row,
                        center_col: col,
                    },
                );
            }

            Operation::RadarScan { row, col } => {
                let mut room = self.ensure_room_mut();
                if room.game_state != GameState::InGame {
                    panic!("Game not started");
                }
                let self_chain = self.runtime.chain_id().to_string();
                if room.current_attacker.as_deref() != Some(&self_chain) {
                    panic!("Not your turn");
                }
                if room.pending_attack.is_some() {
                    panic!("Pending attack not resolved");
                }

                // Check if player has remaining radars
                let mut board = self.state.board.get().clone().expect("Board not found");
                if board.remaining_radars == 0 {
                    panic!("No radars remaining");
                }
                board.remaining_radars -= 1;
                self.state.board.set(Some(board));

                let enemy = self.find_enemy_chain_id(&room).expect("Enemy not found");
                room.pending_attack = Some(battleship_game::Coord { row, col });
                self.set_room(room.clone());
                self.state.last_radar_scan.set(None);

                let attacker_chain_id = self.runtime.chain_id();
                self.runtime.send_message(
                    enemy,
                    CrossChainMessage::RadarScanRequest {
                        attacker_chain_id,
                        start_row: row,
                        start_col: col,
                    },
                );
            }

            Operation::LeaveRoom => {
                let room = self.state.room.get().clone();
                if let Some(room) = room {
                    if room.status == RoomStatus::Active {
                        if let Some(enemy) = self.find_enemy_chain_id(&room) {
                            let self_chain_id = self.runtime.chain_id();
                            self.runtime.send_message(
                                enemy,
                                CrossChainMessage::LeaveNotice {
                                    player_chain_id: self_chain_id,
                                },
                            );
                        }
                    }
                }
                self.state.room.set(None);
                self.state.board.set(None);
                self.state.enemy_view.set(None);
                self.state.subscribed_to_host.set(None);
                self.state.last_reveal.set(None);
            }

            Operation::RequestFriend { target_chain_id } => {
                let target_chain: ChainId = target_chain_id.parse().expect("Invalid chain ID");
                let friends = self.state.friends.get().clone();
                if friends.contains(&target_chain_id) {
                    return;
                }
                let mut sent = self.state.friend_requests_sent.get().clone();
                if !sent.contains(&target_chain_id) {
                    sent.push(target_chain_id.clone());
                    self.state.friend_requests_sent.set(sent);
                    let requester_chain_id = self.runtime.chain_id();
                    self.runtime.send_message(
                        target_chain,
                        CrossChainMessage::FriendRequest { requester_chain_id },
                    );
                }
            }

            Operation::AcceptFriend { requester_chain_id } => {
                let mut received = self.state.friend_requests_received.get().clone();
                if let Some(pos) = received.iter().position(|x| x == &requester_chain_id) {
                    received.remove(pos);
                    self.state.friend_requests_received.set(received);

                    let mut friends = self.state.friends.get().clone();
                    if !friends.contains(&requester_chain_id) {
                        friends.push(requester_chain_id.clone());
                        self.state.friends.set(friends);

                        let target_chain: ChainId =
                            requester_chain_id.parse().expect("Invalid chain ID");
                        let target_chain_id = self.runtime.chain_id();
                        self.runtime.send_message(
                            target_chain,
                            CrossChainMessage::FriendAccepted { target_chain_id },
                        );
                    }
                }
            }

            Operation::DeclineFriend { requester_chain_id } => {
                let mut received = self.state.friend_requests_received.get().clone();
                if let Some(pos) = received.iter().position(|x| x == &requester_chain_id) {
                    received.remove(pos);
                    self.state.friend_requests_received.set(received);
                }
            }

            Operation::InviteFriend { friend_chain_id } => {
                let room = self.ensure_room_mut();
                if !self.is_host(&room) {
                    panic!("Only host can invite");
                }
                if room.status != RoomStatus::Active {
                    panic!("Room not active");
                }
                if room.players.len() >= 2 {
                    panic!("Room full");
                }
                let friends = self.state.friends.get().clone();
                if !friends.contains(&friend_chain_id) {
                    panic!("Not friends");
                }

                let mut sent_invites = self.state.sent_invitations.get().clone();
                if sent_invites.contains(&friend_chain_id) {
                    return;
                }
                sent_invites.push(friend_chain_id.clone());
                self.state.sent_invitations.set(sent_invites);

                let target_chain: ChainId = friend_chain_id.parse().expect("Invalid chain ID");
                let host_chain_id = self.runtime.chain_id();
                let timestamp = self.runtime.system_time().micros().to_string();
                self.runtime.send_message(
                    target_chain,
                    CrossChainMessage::RoomInvitation {
                        host_chain_id,
                        timestamp,
                    },
                );
            }

            Operation::AcceptInvite {
                host_chain_id,
                player_name,
            } => {
                let mut invitations = self.state.room_invitations.get().clone();
                if let Some(pos) = invitations
                    .iter()
                    .position(|inv| inv.host_chain_id == host_chain_id)
                {
                    let invite = invitations[pos].clone();
                    let invite_time: u64 = invite.timestamp.parse().unwrap_or(0);
                    let current_time = self.runtime.system_time().micros();
                    invitations.remove(pos);
                    self.state.room_invitations.set(invitations);

                    if current_time > invite_time && current_time.saturating_sub(invite_time) <= 300_000_000
                    {
                        let target_chain: ChainId =
                            host_chain_id.parse().expect("Invalid host chain ID");
                        let message = CrossChainMessage::JoinRequest {
                            player_chain_id: self.runtime.chain_id(),
                            player_name,
                        };
                        self.runtime.send_message(target_chain, message);
                    }
                }
            }

            Operation::DeclineInvite { host_chain_id } => {
                let mut invitations = self.state.room_invitations.get().clone();
                if let Some(pos) = invitations
                    .iter()
                    .position(|inv| inv.host_chain_id == host_chain_id)
                {
                    invitations.remove(pos);
                    self.state.room_invitations.set(invitations);
                }
            }
        }
    }

    async fn execute_message(&mut self, message: Self::Message) {
        match message {
            CrossChainMessage::JoinRequest {
                player_chain_id,
                player_name,
            } => {
                let mut room = self.ensure_room_mut();
                if !self.is_host(&room) {
                    panic!("Only host can accept joins");
                }
                if room.status != RoomStatus::Active {
                    panic!("Room not active");
                }
                if room.players.len() >= 2 {
                    panic!("Room full");
                }
                let mut sent_invites = self.state.sent_invitations.get().clone();
                let player_str = player_chain_id.to_string();
                if let Some(pos) = sent_invites.iter().position(|x| x == &player_str) {
                    sent_invites.remove(pos);
                    self.state.sent_invitations.set(sent_invites);
                }
                room.players.push(PlayerInfo {
                    chain_id: player_chain_id.to_string(),
                    name: player_name.clone(),
                    board_submitted: false,
                });
                room.game_state = GameState::PlacingBoards;
                self.set_room(room.clone());

                self.runtime.send_message(
                    player_chain_id,
                    CrossChainMessage::InitialStateSync { room: room.clone() },
                );
            }

            CrossChainMessage::InitialStateSync { room } => {
                self.state.room.set(Some(room.clone()));
                self.state
                    .last_notification
                    .set(Some("Room ready".to_string()));
                if let Some(enemy) = self.find_enemy_chain_id(&room) {
                    self.ensure_enemy_view_created(&enemy.to_string());
                }
            }

            CrossChainMessage::RoomSync { room } => {
                self.state.room.set(Some(room.clone()));
                if let Some(enemy) = self.find_enemy_chain_id(&room) {
                    self.ensure_enemy_view_created(&enemy.to_string());
                }
            }

            CrossChainMessage::BoardSubmittedNotice { player_chain_id } => {
                let mut room = self.ensure_room_mut();
                if !self.is_host(&room) {
                    return;
                }
                if let Some(p) = room
                    .players
                    .iter_mut()
                    .find(|p| p.chain_id == player_chain_id.to_string())
                {
                    p.board_submitted = true;
                }
                self.set_room(room.clone());
                let host_chain = self.runtime.chain_id();
                for p in room.players.iter() {
                    if let Ok(target_chain) = p.chain_id.parse::<ChainId>() {
                        if target_chain != host_chain {
                            self.runtime
                                .send_message(target_chain, CrossChainMessage::RoomSync { room: room.clone() });
                        }
                    }
                }
            }

            CrossChainMessage::AttackRequest {
                attacker_chain_id,
                row,
                col,
            } => {
                let mut room = self.ensure_room_mut();
                if room.game_state != GameState::InGame {
                    return;
                }
                if room.current_attacker.as_deref() != Some(&attacker_chain_id.to_string()) {
                    return;
                }

                let mut board = self.state.board.get().clone().expect("Board not submitted");
                let res = apply_attack(&mut board, row, col);
                if let Err(err) = res {
                    let defender_chain_id = self.runtime.chain_id();
                    self.state.last_reveal.set(Some(RevealInfo {
                        attacker_chain_id: attacker_chain_id.to_string(),
                        defender_chain_id: defender_chain_id.to_string(),
                        row,
                        col,
                        valid: false,
                        error: Some(err.clone()),
                        hit: false,
                        sunk: false,
                        sunk_ship_cells: None,
                        adjacent_coords: None,
                        next_attacker: attacker_chain_id.to_string(),
                        game_over: false,
                        winner_chain_id: None,
                        timestamp: self.runtime.system_time().micros().to_string(),
                        blocked_by_ppo: None,
                        affected_cells: None,
                        hits: None,
                    }));
                    self.runtime.send_message(
                        attacker_chain_id,
                        CrossChainMessage::RevealResult {
                            defender_chain_id,
                            row,
                            col,
                            valid: false,
                            error: Some(err),
                            hit: false,
                            sunk: false,
                            sunk_ship_cells: None,
                            adjacent_coords: None,
                            next_attacker: attacker_chain_id,
                            game_over: false,
                            winner_chain_id: None,
                        },
                    );
                    return;
                }

                let (hit, sunk, ship_id, game_over) = res.unwrap();
                let mut sunk_ship_cells = None;
                let mut adjacent_coords = None;
                if sunk {
                    if let Some(ship_id) = ship_id {
                        if let Ok((ship_cells, adjacent)) = apply_sunk_padding(&mut board, ship_id) {
                            sunk_ship_cells = Some(ship_cells);
                            adjacent_coords = Some(adjacent);
                        }
                    }
                }
                self.state.board.set(Some(board));

                let defender_chain_id = self.runtime.chain_id();
                let next_attacker = if hit { attacker_chain_id } else { defender_chain_id };
                room.current_attacker = Some(next_attacker.to_string());
                room.pending_attack = None;
                if game_over {
                    room.game_state = GameState::Ended;
                    room.status = RoomStatus::Ended;
                    room.winner_chain_id = Some(attacker_chain_id.to_string());
                    
                    // Report game result to leaderboard via cross-chain message
                    if let Some(leaderboard_chain_str) = self.state.leaderboard_chain_id.get().clone() {
                        if let Ok(leaderboard_chain) = leaderboard_chain_str.parse::<ChainId>() {
                            self.runtime.send_message(
                                leaderboard_chain,
                                CrossChainMessage::LeaderboardGameResult {
                                    winner_chain_id: attacker_chain_id.to_string(),
                                    loser_chain_id: defender_chain_id.to_string(),
                                },
                            );
                        }
                    }
                }
                self.set_room(room.clone());
                self.state.last_reveal.set(Some(RevealInfo {
                    attacker_chain_id: attacker_chain_id.to_string(),
                    defender_chain_id: defender_chain_id.to_string(),
                    row,
                    col,
                    valid: true,
                    error: None,
                    hit,
                    sunk,
                    sunk_ship_cells: sunk_ship_cells.clone(),
                    adjacent_coords: adjacent_coords.clone(),
                    next_attacker: next_attacker.to_string(),
                    game_over,
                    winner_chain_id: if game_over { Some(attacker_chain_id.to_string()) } else { None },
                    timestamp: self.runtime.system_time().micros().to_string(),
                    blocked_by_ppo: None,
                    affected_cells: None,
                    hits: None,
                }));

                self.runtime.send_message(
                    attacker_chain_id,
                    CrossChainMessage::RevealResult {
                        defender_chain_id,
                        row,
                        col,
                        valid: true,
                        error: None,
                        hit,
                        sunk,
                        sunk_ship_cells,
                        adjacent_coords,
                        next_attacker,
                        game_over,
                        winner_chain_id: if game_over { Some(attacker_chain_id) } else { None },
                    },
                );
            }

            CrossChainMessage::RevealResult {
                defender_chain_id,
                row,
                col,
                valid,
                error,
                hit,
                sunk,
                sunk_ship_cells,
                adjacent_coords,
                next_attacker,
                game_over,
                winner_chain_id,
            } => {
                let mut room = self.ensure_room_mut();
                if room.game_state != GameState::InGame && room.game_state != GameState::Ended {
                    return;
                }
                if let Some(pending) = room.pending_attack {
                    if pending.row != row || pending.col != col {
                        return;
                    }
                } else {
                    return;
                }

                let attacker_chain_id = self.runtime.chain_id().to_string();
                self.state.last_reveal.set(Some(RevealInfo {
                    attacker_chain_id,
                    defender_chain_id: defender_chain_id.to_string(),
                    row,
                    col,
                    valid,
                    error: error.clone(),
                    hit,
                    sunk,
                    sunk_ship_cells: sunk_ship_cells.clone(),
                    adjacent_coords: adjacent_coords.clone(),
                    next_attacker: next_attacker.to_string(),
                    game_over,
                    winner_chain_id: winner_chain_id.map(|c| c.to_string()),
                    timestamp: self.runtime.system_time().micros().to_string(),
                    blocked_by_ppo: None,
                    affected_cells: None,
                    hits: None,
                }));

                if valid {
                    let mut view = self
                        .state
                        .enemy_view
                        .get()
                        .clone()
                        .unwrap_or_else(|| empty_enemy_view(10));
                    if sunk {
                        set_enemy_view_cell(&mut view, row, col, EnemyCell::Sunk).ok();
                        if let Some(cells) = sunk_ship_cells.as_ref() {
                            for c in cells {
                                set_enemy_view_cell(&mut view, c.row, c.col, EnemyCell::Sunk).ok();
                            }
                        }
                        if let Some(adj) = adjacent_coords.as_ref() {
                            for c in adj {
                                let idx = (c.row as usize) * (view.size as usize) + (c.col as usize);
                                if idx < view.cells.len() && view.cells[idx] == EnemyCell::Unknown {
                                    set_enemy_view_cell(&mut view, c.row, c.col, EnemyCell::Miss).ok();
                                }
                            }
                        }
                    } else if hit {
                        set_enemy_view_cell(&mut view, row, col, EnemyCell::Hit).ok();
                    } else {
                        set_enemy_view_cell(&mut view, row, col, EnemyCell::Miss).ok();
                    }
                    self.state.enemy_view.set(Some(view));
                }

                room.current_attacker = Some(next_attacker.to_string());
                room.pending_attack = None;
                if game_over {
                    room.game_state = GameState::Ended;
                    room.status = RoomStatus::Ended;
                    room.winner_chain_id = winner_chain_id.map(|c| c.to_string());
                }
                let room_id = room.room_id.clone();
                self.set_room(room.clone());

                if !valid {
                    return;
                }

                let _ = defender_chain_id;
                let _ = room_id;
            }

            CrossChainMessage::LeaveNotice { player_chain_id } => {
                let mut room = self.ensure_room_mut();
                if room.status != RoomStatus::Active {
                    return;
                }
                let winner_chain_id = self.runtime.chain_id().to_string();
                room.status = RoomStatus::Ended;
                room.game_state = GameState::Ended;
                room.winner_chain_id = Some(winner_chain_id.clone());
                let room_id = room.room_id.clone();
                self.set_room(room);
                let _ = (player_chain_id, room_id);
            }

            CrossChainMessage::FriendRequest { requester_chain_id } => {
                let requester_str = requester_chain_id.to_string();
                let friends = self.state.friends.get().clone();
                if friends.contains(&requester_str) {
                    return;
                }
                let mut received = self.state.friend_requests_received.get().clone();
                if !received.contains(&requester_str) {
                    received.push(requester_str);
                    self.state.friend_requests_received.set(received);
                }
            }

            CrossChainMessage::FriendAccepted { target_chain_id } => {
                let target_str = target_chain_id.to_string();
                let mut friends = self.state.friends.get().clone();
                if !friends.contains(&target_str) {
                    friends.push(target_str.clone());
                    self.state.friends.set(friends);
                }
                let mut sent = self.state.friend_requests_sent.get().clone();
                if let Some(pos) = sent.iter().position(|x| x == &target_str) {
                    sent.remove(pos);
                    self.state.friend_requests_sent.set(sent);
                }
            }

            CrossChainMessage::RoomInvitation { host_chain_id, timestamp } => {
                let host_str = host_chain_id.to_string();
                let mut invitations = self.state.room_invitations.get().clone();
                if !invitations.iter().any(|inv| inv.host_chain_id == host_str) {
                    invitations.push(battleship_game::Invitation {
                        host_chain_id: host_str,
                        timestamp,
                    });
                    self.state.room_invitations.set(invitations);
                }
            }

            CrossChainMessage::RoomInvitationCancelled { host_chain_id } => {
                let host_str = host_chain_id.to_string();
                let mut invitations = self.state.room_invitations.get().clone();
                if let Some(pos) = invitations.iter().position(|inv| inv.host_chain_id == host_str) {
                    invitations.remove(pos);
                    self.state.room_invitations.set(invitations);
                }
            }

            CrossChainMessage::MatchmakingEnqueue {
                player_chain_id,
                player_name,
            } => {
                let mut queue = self.state.matchmaking_queue.get().clone();
                let player_chain_str = player_chain_id.to_string();
                if !queue.iter().any(|p| p.chain_id == player_chain_str) {
                    queue.push(MatchmakingPlayer {
                        chain_id: player_chain_str,
                        player_name: player_name.clone(),
                    });
                    self.state.matchmaking_queue.set(queue.clone());
                }

                let orchestrator_chain_id = self.runtime.chain_id();
                self.runtime.send_message(
                    player_chain_id,
                    CrossChainMessage::MatchmakingEnqueued {
                        orchestrator_chain_id,
                    },
                );

                if queue.len() < 2 {
                    return;
                }

                let host = queue.remove(0);
                let guest = queue.remove(0);
                self.state.matchmaking_queue.set(queue);

                let host_chain_id: ChainId = host.chain_id.parse().expect("Invalid host chain ID");
                let guest_chain_id: ChainId =
                    guest.chain_id.parse().expect("Invalid guest chain ID");
                self.runtime.send_message(
                    host_chain_id,
                    CrossChainMessage::MatchmakingStart {
                        host_name: host.player_name,
                        guest_chain_id,
                        guest_name: guest.player_name,
                    },
                );
                self.runtime.send_message(
                    guest_chain_id,
                    CrossChainMessage::MatchmakingFound { host_chain_id },
                );
            }

            CrossChainMessage::MatchmakingEnqueued {
                orchestrator_chain_id,
            } => {
                self.state.last_notification.set(Some(format!(
                    "Enqueued on {}",
                    orchestrator_chain_id
                )));
            }

            CrossChainMessage::MatchmakingStart {
                host_name,
                guest_chain_id,
                guest_name,
            } => {
                if let Some(room) = self.state.room.get().clone() {
                    if room.status == RoomStatus::Active {
                        return;
                    }
                }

                let chain_id = self.runtime.chain_id().to_string();
                let room_id = self.runtime.system_time().micros().to_string();
                let room = Room {
                    room_id,
                    host_chain_id: chain_id.clone(),
                    status: RoomStatus::Active,
                    game_state: GameState::PlacingBoards,
                    players: vec![
                        PlayerInfo {
                            chain_id: chain_id.clone(),
                            name: host_name,
                            board_submitted: false,
                        },
                        PlayerInfo {
                            chain_id: guest_chain_id.to_string(),
                            name: guest_name,
                            board_submitted: false,
                        },
                    ],
                    current_attacker: None,
                    pending_attack: None,
                    winner_chain_id: None,
                };
                self.state.board.set(None);
                self.state.enemy_view.set(None);
                self.set_room(room.clone());
                self.state.last_reveal.set(None);
                self.state
                    .last_notification
                    .set(Some("Match found (host)".to_string()));
                self.ensure_enemy_view_created(&guest_chain_id.to_string());
                self.runtime.send_message(guest_chain_id, CrossChainMessage::InitialStateSync { room });
            }

            CrossChainMessage::MatchmakingFound { host_chain_id } => {
                self.state.last_notification.set(Some(format!(
                    "Match found. Host: {}",
                    host_chain_id
                )));
            }

            CrossChainMessage::LeaderboardGameResult {
                winner_chain_id,
                loser_chain_id,
            } => {
                // When this message is received on the leaderboard chain,
                // call the leaderboard contract via cross-app call to record the result
                let params = self.runtime.application_parameters();
                if let Some(leaderboard_app_id) = params.leaderboard_app_id {
                    // Call leaderboard contract on this chain to record the game result
                    let leaderboard_op = leaderboard_app::Operation::RecordGameResult {
                        winner_chain_id: winner_chain_id.clone(),
                        loser_chain_id: loser_chain_id.clone(),
                    };
                    self.runtime.call_application(
                        true,
                        leaderboard_app_id.with_abi::<leaderboard_app::LeaderboardAbi>(),
                        &leaderboard_op,
                    );
                }
            }

            CrossChainMessage::HydrogenBombRequest {
                attacker_chain_id,
                center_row,
                center_col,
            } => {
                let defender_chain_id = self.runtime.chain_id();
                let mut board = self.state.board.get().clone().expect("Board not found");
                let size = board.size;
                
                // Calculate 3x3 affected area
                let mut affected_cells = Vec::new();
                for dr in -1i8..=1 {
                    for dc in -1i8..=1 {
                        let r = center_row as i16 + dr as i16;
                        let c = center_col as i16 + dc as i16;
                        if r >= 0 && r < size as i16 && c >= 0 && c < size as i16 {
                            affected_cells.push(battleship_game::Coord { row: r as u8, col: c as u8 });
                        }
                    }
                }
                
                // Check if any PPO blocks this attack
                let mut blocked_by_ppo = false;
                let mut ppo_row_used: Option<u8> = None;
                
                for ad in &mut board.air_defenses {
                    if ad.used {
                        continue;
                    }
                    // PPO covers rows: ad.start_row and ad.start_row + 1
                    let ppo_rows = [ad.start_row, ad.start_row + 1];
                    for cell in &affected_cells {
                        if ppo_rows.contains(&cell.row) {
                            blocked_by_ppo = true;
                            ppo_row_used = Some(ad.start_row);
                            ad.used = true;
                            break;
                        }
                    }
                    if blocked_by_ppo {
                        break;
                    }
                }
                
                let mut hits = Vec::new();
                let mut sunk_ships = Vec::new();
                let mut sunk_ship_cells = Vec::new();
                let mut adjacent_coords = Vec::new();
                let mut game_over = false;
                let mut winner = None;
                let next_attacker;
                
                if blocked_by_ppo {
                    // PPO blocked the attack - turn goes to defender
                    next_attacker = defender_chain_id;
                } else {
                    // Apply damage to all cells in 3x3 area
                    for cell in &affected_cells {
                        let idx = (cell.row as usize) * (size as usize) + (cell.col as usize);
                        if !board.cells[idx].attacked {
                            board.cells[idx].attacked = true;
                            if let Some(ship_id) = board.cells[idx].ship_id {
                                hits.push(cell.clone());
                                // Check if ship is sunk
                                if let Some(ship) = board.ships.iter().find(|s| s.id == ship_id) {
                                    let all_hit = ship.cells.iter().all(|c| {
                                        let sidx = (c.row as usize) * (size as usize) + (c.col as usize);
                                        board.cells[sidx].attacked
                                    });
                                    if all_hit && !sunk_ships.contains(&ship_id) {
                                        sunk_ships.push(ship_id);
                                        for c in &ship.cells {
                                            sunk_ship_cells.push(c.clone());
                                        }
                                        // Add adjacent cells for sunk ship
                                        for sc in &ship.cells {
                                            for dr in -1i8..=1 {
                                                for dc in -1i8..=1 {
                                                    if dr == 0 && dc == 0 { continue; }
                                                    let nr = sc.row as i16 + dr as i16;
                                                    let nc = sc.col as i16 + dc as i16;
                                                    if nr >= 0 && nr < size as i16 && nc >= 0 && nc < size as i16 {
                                                        let coord = battleship_game::Coord { row: nr as u8, col: nc as u8 };
                                                        if !adjacent_coords.contains(&coord) && !sunk_ship_cells.contains(&coord) {
                                                            adjacent_coords.push(coord);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    
                    // Check for game over
                    game_over = board.ships.iter().all(|ship| {
                        ship.cells.iter().all(|c| {
                            let sidx = (c.row as usize) * (size as usize) + (c.col as usize);
                            board.cells[sidx].attacked
                        })
                    });
                    
                    if game_over {
                        winner = Some(attacker_chain_id);
                    }
                    
                    // Mark adjacent cells of sunk ships as attacked on defender's board
                    // so they appear as "attacked" when querying myBoard
                    for coord in &adjacent_coords {
                        let adj_idx = (coord.row as usize) * (size as usize) + (coord.col as usize);
                        if adj_idx < board.cells.len() && !board.cells[adj_idx].attacked {
                            board.cells[adj_idx].attacked = true;
                        }
                    }
                    
                    // Attacker keeps turn if they hit something
                    next_attacker = if !hits.is_empty() { attacker_chain_id } else { defender_chain_id };
                }
                
                self.state.board.set(Some(board));
                
                let mut room = self.ensure_room_mut();
                room.current_attacker = Some(next_attacker.to_string());
                room.pending_attack = None;
                if game_over {
                    room.game_state = GameState::Ended;
                    room.status = RoomStatus::Ended;
                    room.winner_chain_id = winner.map(|c| c.to_string());
                    
                    // Report to leaderboard
                    if let Some(leaderboard_chain_str) = self.state.leaderboard_chain_id.get().clone() {
                        if let Ok(leaderboard_chain) = leaderboard_chain_str.parse::<ChainId>() {
                            self.runtime.send_message(
                                leaderboard_chain,
                                CrossChainMessage::LeaderboardGameResult {
                                    winner_chain_id: attacker_chain_id.to_string(),
                                    loser_chain_id: defender_chain_id.to_string(),
                                },
                            );
                        }
                    }
                }
                self.set_room(room);
                
                // Set last_reveal on defender's chain so defender sees the animation too
                self.state.last_reveal.set(Some(RevealInfo {
                    attacker_chain_id: attacker_chain_id.to_string(),
                    defender_chain_id: defender_chain_id.to_string(),
                    row: center_row,
                    col: center_col,
                    valid: true,
                    error: None,
                    hit: !hits.is_empty(),
                    sunk: !sunk_ships.is_empty(),
                    sunk_ship_cells: if sunk_ship_cells.is_empty() { None } else { Some(sunk_ship_cells.clone()) },
                    adjacent_coords: if adjacent_coords.is_empty() { None } else { Some(adjacent_coords.clone()) },
                    next_attacker: next_attacker.to_string(),
                    game_over,
                    winner_chain_id: winner.map(|c| c.to_string()),
                    timestamp: self.runtime.system_time().micros().to_string(),
                    blocked_by_ppo: Some(blocked_by_ppo),
                    affected_cells: Some(affected_cells.clone()),
                    hits: if hits.is_empty() { None } else { Some(hits.clone()) },
                }));
                
                self.runtime.send_message(
                    attacker_chain_id,
                    CrossChainMessage::HydrogenBombResult {
                        defender_chain_id,
                        center_row,
                        center_col,
                        blocked_by_ppo,
                        ppo_row_used,
                        affected_cells,
                        hits,
                        sunk_ships,
                        sunk_ship_cells,
                        adjacent_coords,
                        next_attacker,
                        game_over,
                        winner_chain_id: winner,
                    },
                );
            }

            CrossChainMessage::HydrogenBombResult {
                defender_chain_id,
                center_row,
                center_col,
                blocked_by_ppo,
                ppo_row_used: _,
                affected_cells,
                hits,
                sunk_ships: _,
                sunk_ship_cells,
                adjacent_coords,
                next_attacker,
                game_over,
                winner_chain_id,
            } => {
                // Update enemy view with results
                if let Some(mut view) = self.state.enemy_view.get().clone() {
                    let size = view.size;
                    for cell in &affected_cells {
                        let idx = (cell.row as usize) * (size as usize) + (cell.col as usize);
                        if idx < view.cells.len() {
                            if hits.contains(cell) {
                                view.cells[idx] = EnemyCell::Hit;
                            } else if !blocked_by_ppo {
                                view.cells[idx] = EnemyCell::Miss;
                            }
                        }
                    }
                    // Mark sunk ships
                    for cell in &sunk_ship_cells {
                        let idx = (cell.row as usize) * (size as usize) + (cell.col as usize);
                        if idx < view.cells.len() {
                            view.cells[idx] = EnemyCell::Sunk;
                        }
                    }
                    // Mark adjacent cells of sunk ships
                    for cell in &adjacent_coords {
                        let idx = (cell.row as usize) * (size as usize) + (cell.col as usize);
                        if idx < view.cells.len() && view.cells[idx] == EnemyCell::Unknown {
                            view.cells[idx] = EnemyCell::Miss;
                        }
                    }
                    self.state.enemy_view.set(Some(view));
                }
                
                let mut room = self.ensure_room_mut();
                room.current_attacker = Some(next_attacker.to_string());
                room.pending_attack = None;
                if game_over {
                    room.game_state = GameState::Ended;
                    room.status = RoomStatus::Ended;
                    room.winner_chain_id = winner_chain_id.clone().map(|c| c.to_string());
                }
                self.set_room(room);

                self.state.last_reveal.set(Some(RevealInfo {
                    attacker_chain_id: self.runtime.chain_id().to_string(), // I am the attacker receiving the result
                    defender_chain_id: defender_chain_id.to_string(), // Sender of this result is defender, but we only have their ID from message usually? Wait, checking message fields.
                    // The message has defender_chain_id field.
                    row: center_row,
                    col: center_col,
                    valid: true,
                    error: None,
                    hit: !hits.is_empty(),
                    sunk: !sunk_ship_cells.is_empty(),
                    sunk_ship_cells: Some(sunk_ship_cells),
                    adjacent_coords: Some(adjacent_coords),
                    next_attacker: next_attacker.to_string(),
                    game_over,
                    winner_chain_id: winner_chain_id.map(|c| c.to_string()),
                    timestamp: self.runtime.system_time().micros().to_string(),
                    blocked_by_ppo: Some(blocked_by_ppo),
                    affected_cells: Some(affected_cells),
                    hits: if hits.is_empty() { None } else { Some(hits) },
                }));
            }

            CrossChainMessage::RadarScanRequest {
                attacker_chain_id,
                start_row,
                start_col,
            } => {
                let defender_chain_id = self.runtime.chain_id();
                let board = self.state.board.get().clone().expect("Board not found");
                let size = board.size;
                
                // Check 3x3 area centered on clicked cell and collect cells with ships
                let mut ship_cells: Vec<battleship_game::Coord> = Vec::new();
                // Centered 3x3: offsets -1 to +1 from center (same as bomb)
                for dr in -1i8..=1i8 {
                    for dc in -1i8..=1i8 {
                        let r = (start_row as i8).saturating_add(dr);
                        let c = (start_col as i8).saturating_add(dc);
                        if r >= 0 && r < size as i8 && c >= 0 && c < size as i8 {
                            let r = r as u8;
                            let c = c as u8;
                            let idx = (r as usize) * (size as usize) + (c as usize);
                            if board.cells[idx].ship_id.is_some() {
                                ship_cells.push(battleship_game::Coord { row: r, col: c });
                            }
                        }
                    }
                }
                
                // Turn always passes to defender after radar use
                let next_attacker = defender_chain_id;
                
                let mut room = self.ensure_room_mut();
                room.current_attacker = Some(next_attacker.to_string());
                room.pending_attack = None;
                self.set_room(room);
                
                // Store radar result on defender's chain too
                self.state.last_radar_scan.set(Some(battleship_game::RadarScanInfo {
                    start_row,
                    start_col,
                    ship_cells: ship_cells.clone(),
                }));
                
                self.runtime.send_message(
                    attacker_chain_id,
                    CrossChainMessage::RadarScanResult {
                        defender_chain_id,
                        start_row,
                        start_col,
                        ship_cells,
                        next_attacker,
                    },
                );
            }

            CrossChainMessage::RadarScanResult {
                defender_chain_id: _,
                start_row,
                start_col,
                ship_cells,
                next_attacker,
            } => {
                // Store radar result for the attacker to see
                self.state.last_radar_scan.set(Some(battleship_game::RadarScanInfo {
                    start_row,
                    start_col,
                    ship_cells,
                }));
                
                let mut room = self.ensure_room_mut();
                room.current_attacker = Some(next_attacker.to_string());
                room.pending_attack = None;
                self.set_room(room);
            }
        }
    }

    async fn process_streams(
        &mut self,
        _streams: Vec<linera_sdk::linera_base_types::StreamUpdate>,
    ) {
    }

    async fn store(mut self) {
        let _ = self.state.save().await;
    }
}
