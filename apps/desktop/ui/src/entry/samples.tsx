import "./show";
import "../fake/index.css";
import { Gallery } from "../fake/Gallery";
import { scenes, type WindowName } from "../fake/scenes";
import { show } from "./show";

const pages: Record<WindowName, string> = {
  launcher: "index.html",
  settings: "settings.html",
  approval: "approval.html",
  strip: "strip.html",
  overlay: "overlay.html",
};

/** Links to every sample, for looking at the interface without the app. */
const index = (
  <main className="samples">
    <h1>Samples</h1>
    <p>Nothing here is real. Each link opens one state of one window with sample data.</p>
    {(Object.keys(pages) as WindowName[]).map((window) => (
      <section key={window}>
        <h2>{window}</h2>
        <ul>
          {scenes[window].map((scene) => (
            <li key={scene}>
              <a href={`${pages[window]}?scene=${scene}`}>{scene}</a>
            </li>
          ))}
        </ul>
      </section>
    ))}
    <a href="samples.html?show=controls">Every control in every state</a>
  </main>
);

show(new URLSearchParams(location.search).get("show") === "controls" ? <Gallery /> : index);
