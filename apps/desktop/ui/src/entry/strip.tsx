import "./show";
import "../strip/index.css";
import { Surrounded } from "../core/system";
import { StripPage } from "../strip/StripPage";
import { connect } from "./connect";
import { show } from "./show";

const link = await connect("strip");
document.documentElement.dataset.window = "clear";
show(
  <Surrounded>
    <StripPage link={link} />
  </Surrounded>,
);
