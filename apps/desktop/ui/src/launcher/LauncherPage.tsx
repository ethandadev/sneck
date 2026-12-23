import { useSyncExternalStore } from "react";
import { SurroundingsContext } from "../core/system";
import { KeyDesk } from "../keys/desk";
import { Note } from "../kit/Note";
import { PictureContext } from "../view/Pictures";
import { ToastLine } from "../view/ToastLine";
import { ViewPage } from "../view/ViewPage";
import { ConfirmPage } from "./ConfirmPage";
import { useCrossing } from "./Crossing";
import type { Launcher } from "./launcher";
import { SearchPage } from "./SearchPage";

/** The main window. */
export function LauncherPage({ launcher }: { launcher: Launcher }) {
  useSyncExternalStore(launcher.subscribe, launcher.version);
  const { view, asking, note, surroundings, looseToast } = launcher;
  useCrossing(
    launcher.crossing,
    ({ started_by }) => {
      if (started_by?.kind === "view") return started_by.view === view?.id;
      return (
        started_by?.kind === "item" &&
        view === undefined &&
        started_by.generation === launcher.search.generation
      );
    },
    () => launcher.endCrossing(),
  );

  const message = note ? (
    <Note
      key={note.id}
      note={note}
      undoing={launcher.isUndoing}
      onUndo={(offer) => launcher.undo(offer)}
      onAskPermission={(problem) => launcher.askPermission(problem)}
      onClose={() => launcher.closeNote()}
    />
  ) : (
    looseToast && (
      <div className="note" data-part>
        <ToastLine
          toast={looseToast[1]}
          isWorking={() => false}
          onPress={(handler) => launcher.pressToast(looseToast[0], handler)}
          onClose={() => launcher.closeToast(looseToast[0])}
        />
      </div>
    )
  );
  const confirm = asking && (
    <ConfirmPage
      key={asking.prepared.id}
      asking={asking}
      onShown={() => launcher.shownPrepared()}
      onHold={(held) => launcher.holdPrepared(held)}
      onConfirm={() => void launcher.confirm()}
      onLeave={() => launcher.dropPrepared()}
    />
  );
  return (
    <SurroundingsContext value={surroundings}>
      <PictureContext value={launcher.pictures}>
        <KeyDesk system={surroundings.system}>
          {view ? (
            <ViewPage
              key={view.id}
              model={view}
              note={message}
              cover={confirm}
              onLeave={() => launcher.leaveView()}
              onReopen={launcher.reopen}
              onUndo={() => launcher.undo()}
              openLink={(url) => launcher.openLink(url)}
              onAskPermission={(problem) => launcher.askPermission(problem)}
            />
          ) : (
            <SearchPage launcher={launcher} note={message} cover={confirm} />
          )}
        </KeyDesk>
      </PictureContext>
    </SurroundingsContext>
  );
}
