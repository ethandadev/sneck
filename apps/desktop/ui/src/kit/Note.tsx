import type { Problem, Tone, UndoOffer } from "@sneck/contracts";
import { RotateCw, Settings2, Undo2, X } from "lucide-react";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { Button } from "./Button";
import { ToneSign } from "./Message";
import { useCountdown } from "./Strip";

export interface NoteContent {
  /** Tells one note from the next. */
  id: number;
  text?: string | undefined;
  problem?: Problem | undefined;
  undo?: UndoOffer | undefined;
  retry?: (() => void) | undefined;
}

/** What happened, at the bottom of the window. Something that went well leaves
 * after a while, and a problem stays until it is closed. */
export function Note({
  note,
  undoing,
  onUndo,
  onAskPermission,
  onClose,
}: {
  note: NoteContent;
  undoing: boolean;
  onUndo: (offer: UndoOffer) => void;
  onAskPermission: (problem: Extract<Problem, { code: "permission-missing" }>) => void;
  onClose: () => void;
}) {
  const surroundings = useSurroundings();
  const { problem, undo, retry } = note;
  const explained = problem && explain(problem, surroundings);
  const isFailure = explained !== undefined && !explained.isPlain;
  const hold = useCountdown(
    note.id,
    () => {
      if (!isFailure) onClose();
    },
    undoing,
  );
  const tone: Tone = isFailure ? "danger" : "plain";
  return (
    <div className="note message-line" data-part {...hold}>
      <ToneSign tone={tone} />
      <p className="note-words message-words" role={isFailure ? "alert" : "status"}>
        {explained ? explained.title : (note.text ?? undo?.what)}
        {explained?.detail && <span className="note-detail">. {explained.detail}</span>}
      </p>
      <div className="message-buttons">
        {undo && (
          <Button size="small" icon={Undo2} loading={undoing} onPress={() => onUndo(undo)}>
            Undo
          </Button>
        )}
        {problem?.code === "permission-missing" && (
          <Button size="small" icon={Settings2} onPress={() => onAskPermission(problem)}>
            Open system settings
          </Button>
        )}
        {explained?.mayRetry && retry && (
          <Button size="small" icon={RotateCw} onPress={retry}>
            Try again
          </Button>
        )}
        <Button kind="quiet" size="small" icon={X} iconOnly onPress={onClose}>
          Close this message
        </Button>
      </div>
    </div>
  );
}
