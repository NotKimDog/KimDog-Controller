import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { startAppearance } from "./lib/appearance";

startAppearance();

const target = document.getElementById("app")!;
target.replaceChildren(); // drop the splash from index.html
const app = mount(App, { target });

export default app;
