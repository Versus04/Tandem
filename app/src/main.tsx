import "@fontsource-variable/figtree";
import "./styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Bar } from "./Bar";
import { hasGlass } from "./bridge";

const bar = location.hash === "#bar";
document.documentElement.classList.toggle("is-bar", bar);
hasGlass().then((on) => document.documentElement.classList.toggle("glass", on), console.error);
createRoot(document.getElementById("root")!).render(bar ? <Bar /> : <App />);
