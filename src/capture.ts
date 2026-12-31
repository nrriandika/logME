import { mount } from "svelte";
import Capture from "./Capture.svelte";
import "./app.css";

mount(Capture, { target: document.getElementById("app")! });
