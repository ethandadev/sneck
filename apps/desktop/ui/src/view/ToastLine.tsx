import type { Toast } from "@sneck/contracts";
import { X } from "lucide-react";
import { useMessageKeys } from "../keys/desk";
import { matches } from "../keys/press";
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
  const buttons = toast.buttons.slice(0, 2);
  useMessageKeys((press) => {
    const button = buttons.find(({ keys }) => keys && matches(press, keys));
    if (!button) return false;
    if (!press.repeat && !isWorking(button.on_press)) onPress(button.on_press);
    return true;
  });
  return (
    <div className="message-line toast">
      <ToneSign tone={tones[toast.kind]} />
      <div className="message-words" role={toast.kind === "failure" ? "alert" : "status"}>
        <strong>{toast.title}</strong>
        {toast.text && <span> {toast.text}</span>}
      </div>
      <div className="message-buttons">
        {buttons.map((button) => (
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
