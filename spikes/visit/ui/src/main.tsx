import { createRoot } from "react-dom/client";

import "@fontsource/atkinson-hyperlegible-mono/latin-400.css";
import "@fontsource/atkinson-hyperlegible-next/latin-400.css";
import "@fontsource/atkinson-hyperlegible-next/latin-600.css";
import "./tokens.css";
import "./style.css";
import { Above, Below } from "./Clicks";
import { Guide } from "./Guide";
import { Launcher } from "./Launcher";

// The app opens each window with the name of its screen after the #.
const screens = { above: Above, below: Below, guide: Guide, launcher: Launcher };
const name = location.hash.slice(1);
const Screen = screens[name as keyof typeof screens] ?? Guide;
document.documentElement.dataset.screen = name;

createRoot(document.getElementById("root")!).render(<Screen />);
