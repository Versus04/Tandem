import "@fontsource-variable/red-hat-text";
import "@fontsource-variable/instrument-sans";
import "@fontsource-variable/spline-sans-mono";
import "./styles.css";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Bar } from "./Bar";

const bar = location.hash === "#bar";
document.documentElement.classList.toggle("is-bar", bar);
createRoot(document.getElementById("root")!).render(bar ? <Bar /> : <App />);
