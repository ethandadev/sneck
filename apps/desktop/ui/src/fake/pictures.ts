import type { Picture, PictureSource, PictureType, Tint } from "@sneck/contracts";

/** A door in a wall, drawn for this and written in every type of picture. */
const doors = {
  png: [
    "image/png",
    "iVBORw0KGgoAAAANSUhEUgAAADAAAAAkAgMAAACyK1GZAAAACVBMVEXO4uj/1lwmVGYnsAw2AAAAL0lEQVR42mNg" +
    "oCZgZGBgYFjFwMAQxsDAwIQsM5g5LBDq/0FcyhgdBqGrGVfhkgEATKsD6EPptD0AAAAASUVORK5CYII=",
  ],
  jpeg: [
    "image/jpeg",
    "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDABQODxIPDRQSEBIXFRQYHjIhHhwcHj0sLiQySUBMS0dARkVQWnNiUFVt" +
    "VkVGZIhlbXd7gYKBTmCNl4x9lnN+gXz/2wBDARUXFx4aHjshITt8U0ZTfHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8" +
    "fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHx8fHz/wAARCAAkADADASIAAhEBAxEB/8QAFwABAQEBAAAAAAAAAAAAAAAA" +
    "AAYEAv/EACIQAQAABgIBBQAAAAAAAAAAAAACBBVTotEREhMDIzFBwf/EABcBAQEBAQAAAAAAAAAAAAAAAAMCAAH/" +
    "xAAXEQEBAQEAAAAAAAAAAAAAAAAAEQES/9oADAMBAAIRAxEAPwClAUNgrMhfwi0VmQv4RaSYvlHWrsBCwBmQjvr6" +
    "fg7+T3O3Hj6/XHzz+OAgl2AMqSrM/fwh0Vmfv4Q6AkHdYQGcbqzP38IdFZn7+EOgaO3X/9k=",
  ],
  webp: [
    "image/webp",
    "UklGRqAAAABXRUJQVlA4IJQAAADQBQCdASowACQAPpE2lEmloyIhPGgAsBIJYwDBsW1hADEZicsOSmhwSFWUiaT0" +
    "pM6Pl3VuucQAAP73ACKVIOkOFch71fB+ymlPmnItYoeKW2Mf90UYdTDcIo+OpbyK2z96Skkd+4g4XwufMgSttKg6" +
    "um/WovbXr8wfspjaVJRP19GGrh0I7A95CCYROgAgytPa8AAA",
  ],
  gif: [
    "image/gif",
    "R0lGODdhMAAkAIEAAM7i6P/WXCZUZgAAACwAAAAAMAAkAEAIiQABCBxIsKDBgwgTKkwooKHDhxAFLJzIMKLFhhQz" +
    "Frx4UaNHABwtfhxJsqTBkBFNLkQZIIBDlQpRQoRJsyZCmQ9tnsSJUSdBnj19CgQqUehQoEaP8kwKEqlGolCdMp1K" +
    "tSpNokyxJtVqlKtQrz7B6hRrk6XLoF+lpl26VW1Yt2PhlpVbMapdjgEBADs=",
  ],
  svg: [
    "image/svg+xml",
    "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCA0OCAzNiI+PHBhdGgg" +
    "ZmlsbD0iI2NlZTJlOCIgZD0iTTAgMGg0OHYzNkgweiIvPjxwYXRoIGZpbGw9IiMyNjU0NjYiIGQ9Ik0xNiA2aDE2" +
    "djI4aDE2djJIMHYtMmgxNnoiLz48cGF0aCBmaWxsPSIjZmZkNjVjIiBkPSJNMjcgMjBoMnYyaC0yeiIvPjwvc3Zn" +
    "Pg==",
  ],
  night: [
    "image/png",
    "iVBORw0KGgoAAAANSUhEUgAAADAAAAAkAgMAAACyK1GZAAAACVBMVEX/1lyGuMgWJi6yLzoDAAAALUlEQVR42mNc" +
    "xYAATAwUclgYGBgYVjMwMIRSwzQ6c/4fwCXD6DAIXc0YiksGAI9PBEjnJxjFAAAAAElFTkSuQmCC",
  ],
  flat: [
    "image/png",
    "iVBORw0KGgoAAAANSUhEUgAAADAAAAAkCAYAAADPRbkKAAAATklEQVR42u3WyQkAIAwAQSP233L8+hU8YbYAdQhC" +
    "SpGkm8WCM/LmG+rvEwAAAAAAAAAAADi7/YYJDLXD96U/AAAAAAAAAPBQsWM/MYGJOti+Az3nN6f2AAAAAElFTkSu" +
    "QmCC",
  ],
} as const satisfies { [name: string]: readonly [PictureType, string] };

export function door(name: keyof typeof doors): PictureSource {
  const [media_type, base64] = doors[name];
  return { from: "data", media_type, base64 };
}

export function picture(source: PictureSource, more: Partial<Picture> = {}): Picture {
  return { source, shape: "plain", ...more };
}

export const exact = (light: string, dark: string | null = null): Tint => ({
  kind: "exact",
  light,
  dark,
});

export const swatch = (color: Tint): Picture => picture({ from: "swatch", color });

