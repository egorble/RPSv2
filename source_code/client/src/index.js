import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { BrowserRouter } from "react-router-dom";
import { LineraContextProvider } from "./context/LineraContext";
import "./index.css";

const root = ReactDOM.createRoot(document.getElementById("root"));
root.render(
	<BrowserRouter>
		<LineraContextProvider>
			<App />
		</LineraContextProvider>
	</BrowserRouter>
);
