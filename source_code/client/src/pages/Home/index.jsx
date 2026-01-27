import { useContext, useMemo, useState, useEffect } from "react";
import { useNavigate } from "react-router-dom";
import Button from "../../components/Button";
import { LineraContext } from "../../context/LineraContext";
import logo_img from "../../images/logo.png";
import scissors_right_hand_img from "../../images/scissors_right_hand.png";
import rock_left_hand_img from "../../images/rock_left_hand.png";
import styles from "./styles.module.css";

const PLAYER_NAME_STORAGE_KEY = "rps_player_name";
// If env var is explicitly set (even empty), use it. Otherwise default to localhost.
const LEADERBOARD_API_BASE = process.env.REACT_APP_LEADERBOARD_API_URL !== undefined
  ? process.env.REACT_APP_LEADERBOARD_API_URL
  : "http://localhost:5055";

const Home = () => {
  const navigate = useNavigate();
  const { ready, initError, chainId, createMatch, searchPlayer, game } = useContext(LineraContext);
  const [friendMenuOpen, setFriendMenuOpen] = useState(false);
  const [leaderboardOpen, setLeaderboardOpen] = useState(false);
  const [leaderboardData, setLeaderboardData] = useState({ players: [], loading: false, error: null });
  const [hostChainIdInput, setHostChainIdInput] = useState("");
  const [playerName, setPlayerName] = useState(() => {
    try {
      return localStorage.getItem(PLAYER_NAME_STORAGE_KEY) || "";
    } catch {
      return "";
    }
  });

  // Fetch leaderboard data when modal opens
  useEffect(() => {
    if (!leaderboardOpen) return;

    const fetchLeaderboard = async () => {
      setLeaderboardData(prev => ({ ...prev, loading: true, error: null }));
      try {
        const response = await fetch(`${LEADERBOARD_API_BASE}/api/leaderboard?limit=20`);
        const result = await response.json();
        if (result.success) {
          setLeaderboardData({ players: result.data.players, loading: false, error: null });
        } else {
          setLeaderboardData({ players: [], loading: false, error: "Failed to load leaderboard" });
        }
      } catch (err) {
        setLeaderboardData({ players: [], loading: false, error: err.message });
      }
    };

    fetchLeaderboard();
  }, [leaderboardOpen]);

  const normalizedPlayerName = useMemo(
    () => String(playerName || "").trim(),
    [playerName]
  );

  const normalizedHostChainId = useMemo(
    () => String(hostChainIdInput || "").trim(),
    [hostChainIdInput]
  );

  const canJoin = useMemo(() => {
    if (!ready) return false;
    if (!normalizedHostChainId) return false;
    if (normalizedHostChainId === "matchmaking") return false;
    return true;
  }, [normalizedHostChainId, ready]);

  const canOpenMenus = normalizedPlayerName.length > 0;

  return (
    <>
      <div className={styles.left}>
        <img src={logo_img} alt="logo" className={styles.logo} />
      </div>
      <div className={styles.right}>
        <img
          src={scissors_right_hand_img}
          alt="paper_hand"
          className={styles.paper_hand}
        />
        <img
          src={rock_left_hand_img}
          alt="rock_hand"
          className={styles.rock_hand}
        />
        <div className={styles.btn_container}>
          <div className={styles.name_block}>
            <input
              className={styles.input}
              value={playerName}
              onChange={(e) => {
                const next = e.target.value;
                setPlayerName(next);
                try {
                  localStorage.setItem(PLAYER_NAME_STORAGE_KEY, next);
                } catch { }
              }}
              placeholder="enter your name"
            />
          </div>
          <Button
            name="play with friend"
            type="friend"
            disabled={!canOpenMenus}
            onClick={() => setFriendMenuOpen(true)}
          />
          <Button
            name="Play with stranger"
            type="stranger"
            disabled={!canOpenMenus || !ready}
            onClick={async () => {
              await searchPlayer(
                normalizedPlayerName || undefined,
                process.env.REACT_APP_LEADERBOARD_CHAIN_ID
              );
              navigate(`/room/matchmaking`);
            }}
          />
          <Button
            name="leaderboard"
            type="leaderboard"
            onClick={() => setLeaderboardOpen(true)}
          />
        </div>
      </div>
      {friendMenuOpen && (
        <div
          className={styles.modal_backdrop}
          onClick={() => setFriendMenuOpen(false)}
        >
          <div className={styles.modal} onClick={(e) => e.stopPropagation()}>
            <div className={styles.modal_header}>
              <div className={styles.modal_title}>PLAY WITH FRIEND</div>
              <button
                className={styles.modal_close}
                type="button"
                onClick={() => setFriendMenuOpen(false)}
              >
                ✕
              </button>
            </div>

            {!ready && (
              <div className={styles.modal_hint}>
                {initError ? `Linera init error: ${initError}` : "Initializing Linera..."}
              </div>
            )}

            {ready && (
              <>
                <div className={styles.section}>
                  <div className={styles.section_title}>CREATE ROOM</div>
                  <div className={styles.section_hint}>
                    Your room id: <span className={styles.mono}>{chainId}</span>
                  </div>
                  <Button
                    name="create room"
                    onClick={async () => {
                      await createMatch(normalizedPlayerName);
                      setFriendMenuOpen(false);
                      navigate(`/room/${chainId}`);
                    }}
                  />
                </div>

                <div className={styles.divider} />

                <div className={styles.section}>
                  <div className={styles.section_title}>JOIN ROOM</div>
                  <div className={styles.section_hint}>
                    Enter host room id and join.
                  </div>
                  <input
                    className={styles.input}
                    value={hostChainIdInput}
                    onChange={(e) => setHostChainIdInput(e.target.value)}
                    placeholder="host chain id"
                  />
                  <Button
                    name="join room"
                    disabled={!canJoin}
                    onClick={() => {
                      if (!canJoin) return;
                      setFriendMenuOpen(false);
                      const name = normalizedPlayerName;
                      const q = name ? `?name=${encodeURIComponent(name)}` : "";
                      navigate(`/room/${normalizedHostChainId}${q}`);
                    }}
                  />
                </div>
              </>
            )}
          </div>
        </div>
      )}
      {leaderboardOpen && (
        <div
          className={styles.modal_backdrop}
          onClick={() => setLeaderboardOpen(false)}
        >
          <div className={styles.modal} onClick={(e) => e.stopPropagation()}>
            <div className={styles.modal_header}>
              <div className={styles.modal_title}>🏆 LEADERBOARD</div>
              <button
                className={styles.modal_close}
                type="button"
                onClick={() => setLeaderboardOpen(false)}
              >
                ✕
              </button>
            </div>

            {leaderboardData.loading && (
              <div className={styles.modal_hint}>Loading leaderboard...</div>
            )}

            {leaderboardData.error && (
              <div className={styles.modal_hint}>
                Error: {leaderboardData.error}
              </div>
            )}

            {!leaderboardData.loading && !leaderboardData.error && (
              <div className={styles.leaderboard_content}>
                {leaderboardData.players.length === 0 ? (
                  <div className={styles.modal_hint}>No players yet. Be the first!</div>
                ) : (
                  <table className={styles.leaderboard_table}>
                    <thead>
                      <tr>
                        <th>#</th>
                        <th>Player</th>
                        <th>W</th>
                        <th>L</th>
                        <th>D</th>
                        <th>Games</th>
                      </tr>
                    </thead>
                    <tbody>
                      {leaderboardData.players.map((player, index) => (
                        <tr key={player.chainId || index}>
                          <td className={styles.rank}>
                            {index === 0 ? '🥇' : index === 1 ? '🥈' : index === 2 ? '🥉' : index + 1}
                          </td>
                          <td className={styles.player_name}>{player.name || 'Anonymous'}</td>
                          <td className={styles.wins}>{player.wins}</td>
                          <td className={styles.losses}>{player.losses}</td>
                          <td className={styles.draws}>{player.draws}</td>
                          <td>{player.gamesPlayed}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* Debug Info Plaque */}
      <div style={{
        position: 'fixed',
        bottom: '10px',
        left: '10px',
        background: 'rgba(0, 0, 0, 0.7)',
        color: '#00ff00',
        padding: '10px',
        borderRadius: '8px',
        fontSize: '10px',
        fontFamily: 'monospace',
        zIndex: 1000,
        pointerEvents: 'none',
        border: '1px solid #333'
      }}>
        <div><strong>MM Chain:</strong> {process.env.REACT_APP_LINERA_MATCHMAKER_CHAIN_ID || '45c6ea1ec5975879c206f4fe7e427a11f21cf75a9e281623bcb43ba1865c8b2c'}</div>
        <div><strong>LB Chain:</strong> {process.env.REACT_APP_LEADERBOARD_CHAIN_ID || '9791946ff0875b01a546bd10e0e7ba152862ebbcf8dc955e9c4f9d349c6bf9ac'}</div>
        <div><strong>Game App:</strong> {process.env.REACT_APP_LINERA_APPLICATION_ID || 'N/A'}</div>
        <div><strong>LB App:</strong> 0a4e84b712c0c00593c702f1bfdcec0a608abbe51198032c9f1b4e06c108212b</div>
        {ready && <div><strong>Round:</strong> {game?.round || '-'}</div>}
      </div>
    </>
  );
};

export default Home;
