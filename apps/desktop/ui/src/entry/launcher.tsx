import "./show";
import "../view/index.css";
import "../approval/index.css";
import { Launcher } from "../launcher/launcher";
import { LauncherPage } from "../launcher/LauncherPage";
import { connect } from "./connect";
import { show } from "./show";

const launcher = new Launcher(await connect("launcher"));
show(<LauncherPage launcher={launcher} />);
void launcher.start();
