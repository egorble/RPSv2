# RPSv2 (Rock–Paper–Scissors on Linera)

This is an on-chain Rock–Paper–Scissors demo built on **Linera**. Each player uses their own **microchain**, and the game progresses via **cross-chain messages** inside a single Linera application.

## Repository layout

- `rps-game/` — Linera application (Rust): contract + service (GraphQL).
- `source_code/client/` — React frontend that talks to the Linera app via `@linera/client`.
- `source_code/server/` — legacy Socket.IO server (the current frontend does not use it).
- `linera-protocol/` — vendored Linera source/docs.

## How the smart contract works (Linera application)

The Linera application is split into:

- **Contract** (executes operations; handles cross-chain messages): [contract.rs](rps-game/src/contract.rs)
- **Service** (exposes GraphQL queries and mutations): [service.rs](rps-game/src/service.rs)

State is stored in Linera views (RootView): [state.rs](rps-game/src/state.rs)

### Core entities

Defined in [lib.rs](rps-game/src/lib.rs):

- `Game`: match snapshot (match id, host chain id, status, players, round, scores, history, winner)
- `Choice`: `Rock | Paper | Scissors`
- `MatchStatus`: `WaitingForPlayer | Active | Ended`
- `RoundRecord`: a per-round result record (including scores after the round)

### Operations (what the client can call)

The client triggers these operations (see `Operation` in [lib.rs](rps-game/src/lib.rs)):

- `CreateMatch { host_name }`: host creates a match on their chain (`WaitingForPlayer`).
- `JoinMatch { host_chain_id, player_name }`: guest sends a `JoinRequest` to the host chain.
- `SearchPlayer { orchestrator_chain_id, player_name }`: matchmaking request via an orchestrator chain.
- `PickAndReady { choice }`: choose a move and mark yourself ready.
- `LeaveMatch`: leave the match (and notify the opponent if present).

### Cross-chain messages

All player-to-player and matchmaking synchronization is implemented with `CrossChainMessage` (see [lib.rs](rps-game/src/lib.rs)).

Main scenarios:

**1) Play with a friend (private room)**

- Guest calls `JoinMatch(hostChainId, playerName)`.
- Guest contract sends `JoinRequest` to the host chain.
- Host receives `JoinRequest`, adds the second player, switches to `Active`, and sends `InitialStateSync { game }` back to the guest.
- Both sides now converge on the same match snapshot.

**2) Matchmaking (play with a stranger)**

- Player calls `SearchPlayer(orchestratorChainId, playerName)`.
- The orchestrator chain keeps a `matchmaking_queue` (it drops entries older than ~5 minutes).
- Once two players are available:
  - orchestrator sends the future host `MatchmakingStart { host_name, guest_chain_id, guest_name }` (host creates an `Active` match)
  - orchestrator sends the guest `MatchmakingFound { host_chain_id }` (so the guest knows which host chain to join)

### Round protocol (player interaction)

A round runs when the match is `Active` and has 2 players.

1) A player calls `PickAndReady(choice)`:
   - local state stores `my_choice` and sets `my_ready = true`
   - sends `ReadyNotice { round }` to the opponent
2) Once a side knows **both players are ready**, it sends `ChoiceReveal { choice }` to the opponent.
3) The **host** computes the outcome (see `round_outcome` in [lib.rs](rps-game/src/lib.rs)):
   - updates scores, increments the round, appends to history (keeps last 50 records)
   - when someone reaches 3 points, sets `Ended` and `winner_chain_id`
   - sends `GameSync { game }` to the guest so both sides stay in sync

## How the frontend works

The frontend is a React SPA: [source_code/client/src](source_code/client/src)

### Linera connection

Most of the integration lives in [LineraContext.js](source_code/client/src/context/LineraContext.js):

- Generates/persists a `mnemonic` in `localStorage` (`linera_mnemonic`).
- Uses the faucet to create a wallet and `claimChain` to obtain a player microchain.
- Connects to the deployed application using `REACT_APP_LINERA_APPLICATION_ID`.
- Reads state via GraphQL queries (`query { ... }`) and performs actions via GraphQL mutations (`mutation { ... }`).
- Keeps UI fresh by:
  - listening to new-block notifications
  - polling `refresh()` about every ~2.5 seconds

### Pages

- **Home** — enter name, create/join room, matchmaking: [Home/index.jsx](source_code/client/src/pages/Home/index.jsx)
- **Room** — match screen, waiting state, round animation: [Room/index.jsx](source_code/client/src/pages/Room/index.jsx)
- **Result** — final screen (first to 3): [Result/index.jsx](source_code/client/src/pages/Result/index.jsx)

## How players interact

### Private room (friend)

- The host creates a match (CreateMatch) and shares the **Room ID** (this is the host `chainId`).
- The guest navigates to `/room/<hostChainId>?name=...`.
- In the Room screen:
  - while the opponent has not joined yet, the host sees “ROOM ID” (with a copy button)
  - once the opponent is present, the move controls appear

### Matchmaking (stranger)

- Player clicks “Play with stranger”; the client calls `SearchPlayer`.
- The orchestrator finds a match and returns `hostChainId` via `lastNotification`.
- The Room page detects that and automatically redirects the guest to `/room/<hostChainId>?name=...`.

## Frontend configuration (env)

`source_code/client/.env`:

- `REACT_APP_LINERA_APPLICATION_ID` (required): the deployed Linera application id.
- `REACT_APP_LINERA_FAUCET_URL` (optional): faucet URL (defaults to Linera testnet faucet).
- `REACT_APP_LINERA_MATCHMAKER_CHAIN_ID` (optional): chain id used as matchmaking orchestrator.

## Local development (frontend)

```bash
cd source_code/client
npm install
npm start
```

## Deploy the Linera application (publish-and-create)

This project ships the Linera application as two WASM binaries: `rps_contract.wasm` and `rps_service.wasm`.

### 1) Build WASM artifacts

```bash
cd rps-game
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
```

Artifacts:

- `rps-game/target/wasm32-unknown-unknown/release/rps_contract.wasm`
- `rps-game/target/wasm32-unknown-unknown/release/rps_service.wasm`

### 2) Publish and create the application

Run (from repo root):

```bash
LINERA_APPLICATION_ID=$(linera --wait-for-outgoing-messages \
  publish-and-create rps-game/target/wasm32-unknown-unknown/release/rps_{contract,service}.wasm)
echo "$LINERA_APPLICATION_ID"
```

Notes:

- This app has an empty instantiation argument (`()`), so you typically don’t need `--json-argument`.
- If your setup requires it, use `--json-argument "null"` (equivalent to unit).

### 3) Configure and redeploy the frontend

Put the printed application id into `source_code/client/.env`:

```env
REACT_APP_LINERA_APPLICATION_ID=<PASTE_THE_ID_HERE>
```

Then rebuild and redeploy the frontend (or rerun `setup_production.sh` on your server).

