import { useState, useContext, useEffect } from "react";
import { LineraContext } from "../../context/LineraContext";
import rock_right_hand_img from "../../images/rock_right_hand.png";
import paper_right_hand_img from "../../images/paper_right_hand.png";
import scissors_right_hand_img from "../../images/scissors_right_hand.png";
import styles from "./styles.module.css";

function Controls() {
  const [option, setOption] = useState("");
  const { myReady, myChoice, pickAndReady } = useContext(LineraContext);

  useEffect(() => {
    if (myReady && myChoice) {
      setOption(String(myChoice).toLowerCase());
      return;
    }
    if (!myReady) {
      setOption("");
    }
  }, [myChoice, myReady]);

  const handleChange = async ({ currentTarget: input }) => {
    const value = input.value;
    setOption(value);
    await pickAndReady(value);
  };

  return (
    <div className={styles.container}>
      <button
        disabled={myReady}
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
        disabled={myReady}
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
        disabled={myReady}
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
    </div>
  );
}

export default Controls;
