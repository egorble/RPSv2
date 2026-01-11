import { useContext } from "react";
import { useNavigate } from "react-router-dom";
import { LineraContext } from "../../context/LineraContext";
import btn_background_img from "../../images/btn_background.png";
import styles from "./styles.module.css";

const Button = ({ name, type, onClick, disabled }) => {
  const navigate = useNavigate();
  const { ready, chainId, createMatch, searchPlayer } = useContext(LineraContext);

  const handleChange = async (type) => {
    if (!ready) return;
    if (type === "friend") {
      await createMatch();
      navigate(`/room/${chainId}`);
      return;
    }
    if (type === "stranger") {
      await searchPlayer();
      navigate(`/room/matchmaking`);
    }
  };

  return (
    <button
      className={styles.btn}
      disabled={disabled}
      onClick={() => {
        if (typeof onClick === "function") return onClick();
        return handleChange(type);
      }}
    >
      <img
        src={btn_background_img}
        alt="btn_background_img"
        className={styles.btn_background_img}
      />
      {name}
    </button>
  );
};

export default Button;
