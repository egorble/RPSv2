import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { BrowserRouter } from "react-router-dom";
import { LineraContextProvider } from "./context/LineraContext";
import ErrorBoundary from "./components/ErrorBoundary";
import "./index.css";

const root = ReactDOM.createRoot(document.getElementById("root"));
root.render(
	<BrowserRouter>
		<LineraContextProvider>
			<ErrorBoundary>
				<App />
			</ErrorBoundary>
		</LineraContextProvider>
	</BrowserRouter>
);
