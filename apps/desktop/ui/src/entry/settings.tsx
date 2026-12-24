import "./show";
import "../settings/index.css";
import { Surrounded } from "../core/system";
import { KeyDesk } from "../keys/desk";
import { SettingsModel } from "../settings/settings";
import { SettingsPage } from "../settings/SettingsPage";
import { connect } from "./connect";
import { show } from "./show";

const model = new SettingsModel(await connect("settings"));
show(
  <Surrounded>
    <KeyDesk>
      <SettingsPage model={model} />
    </KeyDesk>
  </Surrounded>,
);
