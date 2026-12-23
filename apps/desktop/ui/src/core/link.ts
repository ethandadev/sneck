import type { PictureSource } from "@sneck/contracts";

/** The way to the launcher. Inside the app that is Tauri, and in a browser it is
 * the fake core. Every message is one text. */
export interface Link {
  /** Starts the channel. Rejects if nobody answers at the other end. */
  open(receive: (message: string) => void): Promise<void>;
  /** Rejects if the message did not get through. */
  send(message: string): Promise<void>;
  /** Where a picture that only the launcher can read is loaded from. */
  picture(source: PictureSource): string;
}
