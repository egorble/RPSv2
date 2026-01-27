import { useRef, useState, useEffect, useContext, useMemo } from "react";
import { useParams } from "react-router-dom";
import { LineraContext } from "../../context/LineraContext";
import PersonIcon from "@mui/icons-material/Person";
import StarIcon from "@mui/icons-material/Star";
import ContentCopyIcon from "@mui/icons-material/ContentCopy";
import rock_right_hand_img from "../../images/rock_right_hand.png";
import paper_right_hand_img from "../../images/paper_right_hand.png";
import scissors_right_hand_img from "../../images/scissors_right_hand.png";
import styles from "./styles.module.css";

const PlayerTwo = ({ result }) => {
  const [option, setOption] = useState("rock");
  const [score, setScore] = useState(0);
  const [copied, setCopied] = useState(false);
  const rockHand = useRef();
  const { id } = useParams();
  const { isHost, chainId, game, opponentScore, opponentChainId, lastRoundRecord } =
    useContext(LineraContext);
  const isMatchmaking = id === "matchmaking";

  const opponentName = useMemo(() => {
    const players = game?.players;
    if (!Array.isArray(players) || !players.length) return "Opponent";
    const mine = String(chainId || "");
    const opp = players.find((p) => String(p?.chainId || "") !== mine);
    return String(opp?.name || "Opponent");
  }, [chainId, game?.players]);

  useEffect(() => {
    if (result.show) {
      if (lastRoundRecord) {
        let oppChoiceRaw = isHost ? lastRoundRecord.guestChoice : lastRoundRecord.hostChoice;
        let myChoiceRaw = isHost ? lastRoundRecord.hostChoice : lastRoundRecord.guestChoice;

        let finalOption = String(oppChoiceRaw).toLowerCase();
        let finalMy = String(myChoiceRaw).toLowerCase();

        if (finalOption === "frog") {
          if (finalMy === "frog") {
            finalOption = "rock";
          } else {
            finalOption = finalMy;
          }
        }
        setOption(finalOption);
      }
      setScore(opponentScore);
      if (rockHand.current) {
        rockHand.current.style.transform = `rotate(${result.rotate}deg)`;
      }
    } else if (result.reset) {
      setOption("rock");
    } else {
      if (rockHand.current)
        rockHand.current.style.transform = `rotate(${result.rotate}deg)`;
    }
  }, [isHost, lastRoundRecord, opponentScore, result]);

  const handleCopyRoomId = async () => {
    const text = String(chainId || "");
    if (!text) return;

    try {
      if (navigator?.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        const el = document.createElement("textarea");
        el.value = text;
        el.setAttribute("readonly", "");
        el.style.position = "fixed";
        el.style.left = "-9999px";
        document.body.appendChild(el);
        el.select();
        document.execCommand("copy");
        document.body.removeChild(el);
      }

      setCopied(true);
      window.setTimeout(() => setCopied(false), 1200);
    } catch {
      setCopied(false);
    }
  };

  return (
    <div className={styles.container}>
      {!opponentChainId && (
        <div className={styles.opponent_container}>
          <div className={styles.opponent_card}>
            <PersonIcon />
          </div>
          <p className={styles.opponent_text}>
            {isMatchmaking ? "searching opponent..." : "waiting for opponent connection..."}
          </p>
          {isHost && !isMatchmaking && (
            <div className={styles.room_id}>
              <div className={styles.room_id_header}>
                <span className={styles.room_id_label}>ROOM ID</span>
                <button
                  type="button"
                  className={`${styles.copy_button} ${copied ? styles.copied : ""}`}
                  onClick={handleCopyRoomId}
                  disabled={!chainId}
                  aria-label={copied ? "copied" : "copy room id"}
                  title={copied ? "copied" : "copy"}
                >
                  <ContentCopyIcon fontSize="inherit" />
                </button>
              </div>
              <span className={styles.room_id_value}>{chainId}</span>
            </div>
          )}
        </div>
      )}
      {opponentChainId && (
        <div className={styles.player_info}>
          <div className={styles.star_container}>
            {[...Array(3).keys()].map((ele, index) =>
              index + 1 <= score ? (
                <StarIcon
                  key={index}
                  className={`${styles.star} ${styles.active_star}`}
                />
              ) : (
                <StarIcon key={index} className={styles.star} />
              )
            )}
          </div>
          <div className={styles.person}>
            <PersonIcon />
          </div>
          <div className={styles.player_name}>{opponentName}</div>
        </div>
      )}
      {option === "rock" && opponentChainId && (
        <img
          src={rock_right_hand_img}
          alt="rock_right_hand_img"
          className={styles.rock_right_hand_img}
          ref={rockHand}
        />
      )}
      {option === "paper" && opponentChainId && (
        <img
          src={paper_right_hand_img}
          alt="paper_right_hand_img"
          className={styles.paper_right_hand_img}
        />
      )}
      {option === "scissors" && opponentChainId && (
        <img
          src={scissors_right_hand_img}
          alt="scissors_right_hand_img"
          className={styles.scissors_right_hand_img}
        />
      )}
    </div>
  );
};

export default PlayerTwo;
