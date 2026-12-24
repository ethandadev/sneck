import type { Picture, PictureSource, Tint } from "@sneck/contracts";
import { Image, type LucideIcon, Square } from "lucide-react";
import { createContext, type CSSProperties, use, useEffect, useState } from "react";
import { isDark } from "../core/system";
import { Icon } from "../kit/Icon";
import { Drawing } from "./Drawings";
import { tintColor } from "./tint";

/** Where the pictures come from that only the launcher can read. */
export const PictureContext = createContext<(source: PictureSource) => string>(() => "");

/** Gives an element the color of a tint. The style sheet uses it, because on the
 * bar only a tag keeps its own color. */
export function tinted(tint: Tint | null | undefined) {
  if (!tint) return undefined;
  const style = { "--tint": tintColor(tint, isDark() ? "dark" : "light") } as CSSProperties;
  return { "data-tinted": true, style };
}

/** The size of a picture in a text, for its style. An icon is as wide as it is
 * high, and a loaded picture gets the missing side from its shape. */
function sized(source: PictureSource, { width, height }: Size) {
  if (width == null && height == null) return undefined;
  const isSquare = ["icon", "text", "swatch"].includes(source.from);
  const wide = width ?? (isSquare ? height : undefined);
  const high = height ?? (isSquare ? width : undefined);
  const style = {
    "--picture-width": `${wide}px`,
    "--picture-height": `${high}px`,
    "--picture-shape": `${wide} / ${high}`,
  } as CSSProperties;
  return { by: wide == null ? "height" : high == null ? "width" : "both", style };
}

interface Size {
  width?: number | null | undefined;
  height?: number | null | undefined;
}

/** A picture of any source. It is never the only sign of anything, so it has no
 * words unless its owner sent some. */
export function PictureView({
  picture,
  words,
  large = false,
  size,
}: {
  picture: Picture;
  words?: string | null | undefined;
  /** Fills its cell or page and is no icon. */
  large?: boolean;
  /** In points, for a picture in a text. */
  size?: Size | undefined;
}) {
  const [failed, setFailed] = useState<PictureSource[]>([]);
  const wanted = [
    isDark() ? (picture.dark_source ?? picture.source) : picture.source,
    picture.fallback,
  ];
  const source = wanted.find((one) => one && !failed.includes(one));
  const tint = tinted(picture.tint);
  const drawn = size && source && sized(source, size);
  return (
    <span
      className={large ? "picture picture-large" : "picture"}
      data-shape={picture.shape}
      data-sized={drawn?.by}
      {...tint}
      style={{ ...tint?.style, ...drawn?.style }}
      role={words ? "img" : undefined}
      aria-label={words ?? undefined}
    >
      {source ? (
        <Source
          source={source}
          large={large}
          onFail={() => setFailed((before) => [...before, source])}
        />
      ) : (
        <Icon of={Image} />
      )}
    </span>
  );
}

function Source({
  source,
  large,
  onFail,
}: {
  source: PictureSource;
  large: boolean;
  onFail: () => void;
}) {
  const address = use(PictureContext);
  switch (source.from) {
    case "icon":
      return <NamedIcon name={source.name} />;
    case "text":
      return (
        <span className={large ? "picture-text picture-text-large" : "picture-text"} aria-hidden>
          {source.text}
        </span>
      );
    case "drawing":
      return <Drawing name={source.name} />;
    case "swatch":
      return <span className="picture-swatch" style={swatchStyle(source.color)} />;
    case "data":
    case "asset":
    case "file":
    case "file-icon":
    case "app-icon":
    case "web":
      return (
        <img
          className="picture-image"
          // An SVG can hold more than a picture, and inside an image element
          // nothing of that runs or loads.
          src={
            source.from === "data"
              ? `data:${source.media_type};base64,${source.base64}`
              : address(source)
          }
          alt=""
          loading="lazy"
          decoding="async"
          draggable={false}
          onError={onFail}
        />
      );
  }
}

/** The exact color, because it is what the picture is about. */
function swatchStyle(color: Tint): CSSProperties | undefined {
  if (color.kind === "named") return { background: tintColor(color, "light") };
  return { background: isDark() ? (color.dark ?? color.light) : color.light };
}

type IconSet = Record<string, LucideIcon>;
let icons: IconSet | undefined;
let loading: Promise<IconSet> | undefined;

/** Reads all icons. The window does it before anything needs one, so that no
 * row waits for its icon. */
export function loadIcons(): Promise<IconSet> {
  loading ??= import("./allIcons").then((all) => (icons = all as unknown as IconSet));
  return loading;
}

/** An icon that an action or an extension names. The names are those of Lucide,
 * such as `clock-3`. */
function NamedIcon({ name }: { name: string }) {
  const [set, setSet] = useState(icons);
  useEffect(() => {
    if (set) return;
    let isGone = false;
    void loadIcons().then((all) => {
      if (!isGone) setSet(all);
    });
    return () => {
      isGone = true;
    };
  }, [set]);
  if (!set) return <span className="icon" />;
  return <Icon of={set[`Lucide${pascal(name)}`] ?? Square} />;
}

function pascal(name: string): string {
  return name
    .split("-")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join("");
}
