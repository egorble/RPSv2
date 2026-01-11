import { useEffect, useMemo, useState, useContext } from "react";
import { useNavigate } from "react-router-dom";
import { LineraContext } from "../../context/LineraContext";
import Button from "../../components/Button";
import win_background_img from "../../images/win_background.png";
import rock_left_hand_img from "../../images/rock_left_hand.png";
import scissors_right_hand_img from "../../images/scissors_right_hand.png";
import win_board_img from "../../images/win_board.png";
import lose_board_1_img from "../../images/lose_board_1.png";
import lose_board_2_img from "../../images/lose_board_2.png";
import lose_board_3_img from "../../images/lose_board_3.png";
import styles from "./styles.module.css";

const Result = () => {
  const [boardImg, setBoardImg] = useState("");
  const navigate = useNavigate();
  const { ready, finalResult, myScore, opponentScore, leaveMatch } = useContext(LineraContext);

  const derivedScores = useMemo(() => {
    if (finalResult && (Number(finalResult.myScore) >= 3 || Number(finalResult.opponentScore) >= 3)) {
      return { mine: Number(finalResult.myScore ?? 0), opp: Number(finalResult.opponentScore ?? 0) };
    }
    return { mine: Number(myScore ?? 0), opp: Number(opponentScore ?? 0) };
  }, [finalResult, myScore, opponentScore]);

  const didWin = useMemo(() => {
    return derivedScores.mine >= 3;
  }, [derivedScores.mine]);

  useEffect(() => {
    if (!ready) return;
    const score = derivedScores.mine;

    if (didWin) setBoardImg(win_board_img);
    else if (score === 2) setBoardImg(lose_board_2_img);
    else if (score === 1) setBoardImg(lose_board_1_img);
    else setBoardImg(lose_board_3_img);
  }, [derivedScores.mine, didWin, ready]);

  return (
    <div className={styles.container}>
      {didWin && (
        <img
          src={win_background_img}
          alt="win_background_img"
          className={styles.win_background_img}
        />
      )}
      <img
        src={rock_left_hand_img}
        alt="rock_left_hand_img"
        className={styles.rock_hand}
      />
      <img
        src={scissors_right_hand_img}
        alt="scissors_right_hand_img"
        className={styles.scissors_hand}
      />
      <img src={boardImg} alt="boardImg" className={styles.board_img} />
      <div className={styles.btn_container}>
        <Button
          name="back to lobby"
          onClick={async () => {
            try {
              await leaveMatch();
            } finally {
              navigate("/");
            }
          }}
        />
      </div>
    </div>
  );
};

export default Result;
