import { useState, useContext, useEffect } from "react";
import { LineraContext } from "../../context/LineraContext";
import rock_right_hand_img from "../../images/rock_right_hand.png";
import paper_right_hand_img from "../../images/paper_right_hand.png";
import scissors_right_hand_img from "../../images/scissors_right_hand.png";
import frog_icon_img from "../../images/frog_icon.png";
import styles from "./styles.module.css";

function Controls() {
  const [option, setOption] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const { myReady, myChoice, pickAndReady, isHost, game } = useContext(LineraContext);
  const frogUsed = isHost ? game?.hostFrogUsed : game?.guestFrogUsed;

  useEffect(() => {
    if (myReady && myChoice) {
      setOption(String(myChoice).toLowerCase());
      return;
    }
    if (!myReady) {
      setOption("");
      setSubmitting(false);
    }
  }, [myChoice, myReady]);

  const handleChange = async ({ currentTarget: input }) => {
    if (submitting || myReady) return;
    setSubmitting(true);
    const value = input.value;
    setOption(value);
    try {
      await pickAndReady(value);
    } catch (e) {
      setSubmitting(false);
      setOption("");
    }
  };

  return (
    <div className={styles.container}>
      <button
        disabled={myReady || submitting}
        className={
          option === "rock"
            ? `${styles.option_btn} ${styles.option_btn_active}`
            : styles.option_btn
        }
        onClick={handleChange}
        value="rock"
      >
        <img
          src={rock_right_hand_img}
          alt="rock_hand"
          className={styles.option_btn_img}
        />
      </button>
      <button
        disabled={myReady || submitting}
        className={
          option === "paper"
            ? `${styles.option_btn} ${styles.option_btn_active}`
            : styles.option_btn
        }
        onClick={handleChange}
        value="paper"
      >
        <img
          src={paper_right_hand_img}
          alt="rock_hand"
          className={styles.option_btn_img}
        />
      </button>
      <button
        disabled={myReady || submitting}
        className={
          option === "scissors"
            ? `${styles.option_btn} ${styles.option_btn_active}`
            : styles.option_btn
        }
        onClick={handleChange}
        value="scissors"
      >
        <img
          src={scissors_right_hand_img}
          alt="rock_hand"
          className={styles.option_btn_img}
        />
      </button>
      <button
        disabled={myReady || submitting || frogUsed}
        className={
          option === "frog"
            ? `${styles.option_btn} ${styles.option_btn_active}`
            : styles.option_btn
        }
        onClick={handleChange}
        value="frog"
        title={frogUsed ? "Already used" : "Copy opponent's move (1 per game)"}
        style={frogUsed ? { opacity: 0.5, cursor: "not-allowed" } : {}}
      >
        <img
          src={frog_icon_img}
          alt="frog_hand"
          className={styles.option_btn_img}
          style={{ rotate: "0deg" }}
        />
      </button>
    </div>
  );
}

export default Controls;
