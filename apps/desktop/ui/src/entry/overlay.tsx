import "./show";
import "../overlay/index.css";
import { OverlayPage } from "../overlay/OverlayPage";
import { connect } from "./connect";
import { show } from "./show";

const link = await connect("overlay");
document.documentElement.dataset.window = "clear";
show(<OverlayPage link={link} />);
