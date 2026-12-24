import type { Toast } from "@sneck/contracts";
import { X } from "lucide-react";
import { Button } from "../kit/Button";
import { ToneSign } from "../kit/Message";

const tones = { working: "working", success: "success", failure: "danger" } as const;

/** The short message of an extension, in the place of the sentence. */
export function ToastLine({
  toast,
  isWorking,
  onPress,
  onClose,
}: {
  toast: Toast;
  isWorking: (handler: string) => boolean;
  onPress: (handler: string) => void;
  onClose: () => void;
}) {
  return (
    <div className="message-line toast">
      <ToneSign tone={tones[toast.kind]} />
      <div className="message-words" role={toast.kind === "failure" ? "alert" : "status"}>
        <strong>{toast.title}</strong>
        {toast.text && <span> {toast.text}</span>}
      </div>
      <div className="message-buttons">
        {toast.buttons.slice(0, 2).map((button) => (
          <Button
            key={button.on_press}
            size="small"
            keys={button.keys ?? undefined}
            loading={isWorking(button.on_press)}
            onPress={() => onPress(button.on_press)}
          >
            {button.title}
          </Button>
        ))}
        {toast.kind !== "working" && (
          <Button kind="quiet" size="small" icon={X} iconOnly onPress={onClose}>
            Close this message
          </Button>
        )}
      </div>
    </div>
  );
}
