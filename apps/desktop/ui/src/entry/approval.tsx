import "./show";
import "../view/index.css";
import "../approval/index.css";
import { Approval } from "../approval/approval";
import { ApprovalPage } from "../approval/ApprovalPage";
import { guessSurroundings, SurroundingsContext } from "../core/system";
import { KeyDesk } from "../keys/desk";
import { connect } from "./connect";
import { show } from "./show";

const approval = new Approval(await connect("approval"));
const surroundings = guessSurroundings();
show(
  <SurroundingsContext value={surroundings}>
    <KeyDesk system={surroundings.system}>
      <ApprovalPage approval={approval} />
    </KeyDesk>
  </SurroundingsContext>,
);
void approval.start();
