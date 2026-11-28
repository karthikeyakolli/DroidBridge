import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/player.css";
import { App } from "./App";
import { PlayerApp } from "./PlayerApp";

// Hash-route the player window: when the URL contains #/player, render PlayerApp.
// All other routes render the main dashboard App.
const isPlayerWindow = window.location.hash === "#/player";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {isPlayerWindow ? <PlayerApp /> : <App />}
  </StrictMode>,
);
