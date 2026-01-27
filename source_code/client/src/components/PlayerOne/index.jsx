import { useEffect, useRef, useState, useContext, useMemo } from "react";
import { LineraContext } from "../../context/LineraContext";
import PersonIcon from "@mui/icons-material/Person";
import StarIcon from "@mui/icons-material/Star";
import rock_left_hand_img from "../../images/rock_left_hand.png";
import paper_left_hand_img from "../../images/paper_left_hand.png";
import scissors_left_hand_img from "../../images/scissors_left_hand.png";
import styles from "./styles.module.css";

const PlayerOne = ({ result }) => {
  const [option, setOption] = useState("rock");
  const [score, setScore] = useState(0);
  const rockHand = useRef();
  const { isHost, chainId, game, myScore, lastRoundRecord } = useContext(LineraContext);

  const myName = useMemo(() => {
    const players = game?.players;
    if (!Array.isArray(players) || !players.length) return "You";
    const mine = String(chainId || "");
    const me = players.find((p) => String(p?.chainId || "") === mine);
    return String(me?.name || "You");
  }, [chainId, game?.players]);

  useEffect(() => {
    if (result.show) {
      if (lastRoundRecord) {
        let myChoiceRaw = isHost ? lastRoundRecord.hostChoice : lastRoundRecord.guestChoice;
        let oppChoiceRaw = isHost ? lastRoundRecord.guestChoice : lastRoundRecord.hostChoice;

        let finalOption = String(myChoiceRaw).toLowerCase();
        let finalOpp = String(oppChoiceRaw).toLowerCase();

        if (finalOption === "frog") {
          if (finalOpp === "frog") {
            finalOption = "rock";
          } else {
            finalOption = finalOpp;
          }
        }
        setOption(finalOption);
      }
      setScore(myScore);
      if (rockHand.current) {
        rockHand.current.style.transform = `rotate(${result.rotate}deg)`;
      }
    } else if (result.reset) {
      setOption("rock");
    } else {
      if (rockHand.current) {
        rockHand.current.style.transform = `rotate(${result.rotate}deg)`;
      }
    }
  }, [isHost, lastRoundRecord, myScore, result]);

  return (
    <div className={styles.container}>
      <div className={styles.player_info}>
        <div className={styles.person}>
          <PersonIcon />
        </div>
        <div className={styles.player_name}>{myName}</div>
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
      </div>
      {option === "rock" && (
        <img
          src={rock_left_hand_img}
          alt="rock_left_hand_img"
          className={styles.rock_left_hand_img}
          ref={rockHand}
        />
      )}
      {option === "paper" && (
        <img
          src={paper_left_hand_img}
          alt="paper_left_hand_img"
          className={styles.paper_left_hand_img}
        />
      )}
      {option === "scissors" && (
        <img
          src={scissors_left_hand_img}
          alt="scissors_left_hand_img"
          className={styles.scissors_left_hand_img}
        />
      )}
    </div>
  );
};

export default PlayerOne;
