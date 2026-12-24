import { PICTURE_SCHEME, type PictureSource } from "@sneck/contracts";
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import type { Link } from "./link";

/** The two commands that the app shell has to offer. The launcher tells the
 * windows apart by the one that calls, never by what it says. */
const OPEN = "open_channel";
const SEND = "send_message";

/** The link inside the app. */
export class TauriLink implements Link {
  async open(receive: (message: string) => void): Promise<void> {
    await invoke(OPEN, { messages: new Channel<string>(receive) });
  }

  async send(message: string): Promise<void> {
    await invoke(SEND, { message });
  }

  picture(source: PictureSource): string {
    return convertFileSrc(JSON.stringify(source), PICTURE_SCHEME);
  }
}
