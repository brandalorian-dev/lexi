import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";

const target = document.getElementById("app");
if (!target) throw new Error("Missing #app element");

export default mount(App, { target });

// The page's fallback font, before the first file needs it. Left to that file, its text was
// laid out twice, without the font and with it: 30 ms more for a chapter of 5,000 words.
for (const style of ["", "italic "]) void document.fonts?.load(`${style}1em Gelasio`).catch(() => {});
