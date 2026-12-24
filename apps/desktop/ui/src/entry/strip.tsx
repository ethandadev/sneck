import "./show";
import "../strip/index.css";
import { Surrounded } from "../core/system";
import { Strip } from "../strip/strip";
import { StripPage } from "../strip/StripPage";
import { connect } from "./connect";
import { show } from "./show";

const strip = new Strip(await connect("strip"));
document.documentElement.dataset.window = "clear";
show(
  <Surrounded>
    <StripPage strip={strip} />
  </Surrounded>,
);
strip.start();
