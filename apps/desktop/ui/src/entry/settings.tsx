import "./show";
import "../settings/index.css";
import { guessSurroundings, SurroundingsContext } from "../core/system";
import { KeyDesk } from "../keys/desk";
import { SettingsModel } from "../settings/settings";
import { SettingsPage } from "../settings/SettingsPage";
import { connect } from "./connect";
import { show } from "./show";

const model = new SettingsModel(await connect("settings"));
const surroundings = guessSurroundings();
show(
  <SurroundingsContext value={surroundings}>
    <KeyDesk system={surroundings.system}>
      <SettingsPage model={model} />
    </KeyDesk>
  </SurroundingsContext>,
);
