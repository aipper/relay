import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./app.css";
import App from "./App.svelte";
import { mount } from "svelte";

const target = document.getElementById("app");
if (!target) {
  throw new Error('missing mount element "#app"');
}

mount(App, { target });
