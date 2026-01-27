import express from 'express';
import cors from 'cors';
import { createClient } from 'graphql-ws';
import WebSocket from 'ws';
import dotenv from 'dotenv';
import fs from 'fs';
import path from 'path';

// Load configuration from .env if available
const envPath = path.join(process.cwd(), '.env');
if (fs.existsSync(envPath)) {
    dotenv.config({ path: envPath });
    console.log('📝 Loaded configuration from .env');
}

// Configuration
const LINERA_NODE_URL = process.env.LINERA_NODE_URL || 'http://localhost:6666';
const LINERA_WS_URL = process.env.LINERA_WS_URL || 'ws://localhost:6666/ws';
const LINERA_LEADERBOARD_CHAIN_ID = process.env.LINERA_LEADERBOARD_CHAIN_ID || '9791946ff0875b01a546bd10e0e7ba152862ebbcf8dc955e9c4f9d349c6bf9ac';
const LINERA_LEADERBOARD_APP_ID = process.env.LINERA_LEADERBOARD_APP_ID || '0a4e84b712c0c00593c702f1bfdcec0a608abbe51198032c9f1b4e06c108212b';
const SERVER_PORT = process.env.LEADERBOARD_SERVER_PORT || 5055;

console.log(`🚀 Leaderboard Server Config:`);
console.log(`   Chain: ${LINERA_LEADERBOARD_CHAIN_ID.substring(0, 16)}...`);
console.log(`   App: ${LINERA_LEADERBOARD_APP_ID.substring(0, 16)}...`);
console.log(`   Linera Node: ${LINERA_NODE_URL}`);

// In-memory cache for leaderboard data
let leaderboardCache = {
    players: [],
    playerCount: 0,
    lastUpdated: null
};

// Known player chain IDs (we track them as games are reported)
let knownPlayerChainIds = new Set();

// Fetch player stats from Linera for a specific chain ID
async function fetchPlayerStats(chainId) {
    const url = `${LINERA_NODE_URL}/chains/${LINERA_LEADERBOARD_CHAIN_ID}/applications/${LINERA_LEADERBOARD_APP_ID}`;
    const query = `
        query GetPlayerStats($chainId: String!) {
            playerStats(chainId: $chainId) {
                name
                wins
                losses
                draws
                gamesPlayed
            }
        }
    `;

    try {
        const response = await fetch(url, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
                query,
                variables: { chainId }
            }),
        });

        if (!response.ok) {
            console.error(`❌ HTTP Error for ${chainId}: ${response.status}`);
            return null;
        }

        const result = await response.json();
        if (result.errors) {
            console.error(`❌ GraphQL Errors for ${chainId}:`, JSON.stringify(result.errors, null, 2));
            return null;
        }

        if (result.data && result.data.playerStats) {
            return {
                chainId,
                ...result.data.playerStats
            };
        }
        return null;
    } catch (e) {
        console.error(`❌ Fetch Exception for ${chainId}:`, e.message);
        return null;
    }
}

// Fetch all players directly from the leaderboard contract
// Fetch all players directly from the leaderboard contract
async function fetchAllPlayers() {
    const url = `${LINERA_NODE_URL}/chains/${LINERA_LEADERBOARD_CHAIN_ID}/applications/${LINERA_LEADERBOARD_APP_ID}`;
    const query = `
        query GetLeaderboard {
            leaderboard(limit: 1000) {
                chainId
                name
                wins
                losses
                draws
                gamesPlayed
            }
        }
    `;

    try {
        console.log(`📡 Fetching from: ${url}`);
        const response = await fetch(url, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ query }),
        });

        if (!response.ok) {
            console.error(`❌ HTTP Error fetching leaderboard: ${response.status} ${response.statusText}`);
            const text = await response.text();
            console.error(`   Response: ${text.substring(0, 200)}...`);
            return null; // Return null on error
        }

        const result = await response.json();
        if (result.errors) {
            console.error(`❌ GraphQL Errors fetching leaderboard:`, JSON.stringify(result.errors, null, 2));
            return null; // Return null on error
        }

        return result.data?.leaderboard || [];
    } catch (e) {
        console.error(`❌ Fetch Exception for leaderboard:`, e.message);
        if (e.cause) console.error(`   Cause:`, e.cause);
        return null; // Return null on network error
    }
}

// Update cache with fresh data
async function updateCache() {
    console.log('🔄 Updating leaderboard cache...');
    const players = await fetchAllPlayers();

    if (players === null) {
        console.warn('⚠️ Cache update skipped due to fetch error.');
        return;
    }

    leaderboardCache = {
        players,
        playerCount: players.length,
        lastUpdated: new Date().toISOString()
    };
    console.log(`✅ Cache updated: ${leaderboardCache.players.length} players`);
}

// Add a player to known list
function trackPlayer(chainId) {
    if (chainId && !knownPlayerChainIds.has(chainId)) {
        knownPlayerChainIds.add(chainId);
        console.log(`➕ Tracking new player: ${chainId.substring(0, 16)}...`);
    }
}

// Initialize Express server
const app = express();
app.use(cors());
app.use(express.json());

// REST API endpoints

// GET /api/leaderboard - Get full leaderboard
app.get('/api/leaderboard', async (req, res) => {
    const limit = parseInt(req.query.limit) || 50;

    // If cache is empty or stale, refresh it
    if (leaderboardCache.players.length === 0 ||
        !leaderboardCache.lastUpdated ||
        Date.now() - new Date(leaderboardCache.lastUpdated).getTime() > 60000) {
        await updateCache();
    }

    const players = leaderboardCache.players.slice(0, limit);

    res.json({
        success: true,
        data: {
            players,
            playerCount: leaderboardCache.playerCount,
            lastUpdated: leaderboardCache.lastUpdated
        }
    });
});

// GET /api/leaderboard/player/:chainId - Get specific player stats
app.get('/api/leaderboard/player/:chainId', async (req, res) => {
    const { chainId } = req.params;

    // Track this player
    trackPlayer(chainId);

    // Fetch fresh stats for this player
    const player = await fetchPlayerStats(chainId);

    if (player) {
        // Find rank in cache
        const cachedIndex = leaderboardCache.players.findIndex(p => p.chainId === chainId);
        const rank = cachedIndex >= 0 ? cachedIndex + 1 : null;

        res.json({
            success: true,
            data: { ...player, rank }
        });
    } else {
        res.json({
            success: true,
            data: {
                chainId,
                name: 'Unknown',
                wins: 0,
                losses: 0,
                draws: 0,
                gamesPlayed: 0,
                rank: null
            }
        });
    }
});

// GET /api/leaderboard/stats - Get overall stats
app.get('/api/leaderboard/stats', (req, res) => {
    res.json({
        success: true,
        data: {
            playerCount: leaderboardCache.playerCount,
            lastUpdated: leaderboardCache.lastUpdated
        }
    });
});

// POST /api/leaderboard/refresh - Force refresh cache
app.post('/api/leaderboard/refresh', async (req, res) => {
    await updateCache();
    res.json({
        success: true,
        message: 'Cache refreshed',
        lastUpdated: leaderboardCache.lastUpdated
    });
});

// POST /api/leaderboard/track - Track a player chain ID
app.post('/api/leaderboard/track', (req, res) => {
    const { chainId } = req.body;
    if (chainId) {
        trackPlayer(chainId);
        res.json({ success: true, message: 'Player tracked' });
    } else {
        res.status(400).json({ success: false, error: 'Missing chainId' });
    }
});

// Start WebSocket subscription for real-time updates
function startSubscription() {
    console.log('📡 Starting WebSocket subscription...');

    try {
        const wsClient = createClient({
            url: LINERA_WS_URL,
            webSocketImpl: WebSocket,
            connectionParams: {
                chainId: LINERA_LEADERBOARD_CHAIN_ID,
                applicationId: LINERA_LEADERBOARD_APP_ID
            },
            on: {
                connected: () => console.log('✅ WebSocket connected'),
                error: (err) => {
                    console.error('❌ WebSocket error:', err.message || err);
                    // Fallback to polling
                    startPolling();
                }
            }
        });

        const subscription = `subscription { notifications(chainId: "${LINERA_LEADERBOARD_CHAIN_ID}") }`;

        wsClient.subscribe(
            { query: subscription },
            {
                next: () => {
                    console.log('🔔 Notification received - updating cache');
                    updateCache();
                },
                error: (err) => {
                    console.error('❌ Subscription error:', err);
                    startPolling();
                },
                complete: () => console.log('✅ Subscription complete')
            }
        );
    } catch (e) {
        console.error('❌ Failed to start subscription:', e.message);
        startPolling();
    }
}

// Fallback polling mode
let pollingInterval = null;
function startPolling() {
    if (pollingInterval) return;
    console.log('🔄 Fallback: Polling mode (30s)...');
    pollingInterval = setInterval(updateCache, 30000);
}

// Main start function
async function start() {
    console.log('🚀 Starting Leaderboard Server...');

    // Initial cache load
    await updateCache();

    // Start Express server
    app.listen(SERVER_PORT, () => {
        console.log(`✅ Leaderboard API running on http://localhost:${SERVER_PORT}`);
        console.log(`   GET  /api/leaderboard           - Get leaderboard`);
        console.log(`   GET  /api/leaderboard/player/:id - Get player stats`);
        console.log(`   GET  /api/leaderboard/stats     - Get overall stats`);
        console.log(`   POST /api/leaderboard/refresh   - Force refresh`);
        console.log(`   POST /api/leaderboard/track     - Track a player`);
    });

    // Start real-time subscription
    startSubscription();
}

start();
