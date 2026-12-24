import "./show";
import "../view/index.css";
import "../approval/index.css";
import { Approval } from "../approval/approval";
import { ApprovalPage } from "../approval/ApprovalPage";
import { Surrounded } from "../core/system";
import { KeyDesk } from "../keys/desk";
import { connect } from "./connect";
import { show } from "./show";

const approval = new Approval(await connect("approval"));
show(
  <Surrounded>
    <KeyDesk>
      <ApprovalPage approval={approval} />
    </KeyDesk>
  </Surrounded>,
);
void approval.start();
