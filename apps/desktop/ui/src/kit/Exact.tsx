import { Fragment, type ReactNode } from "react";
import { exactPieces } from "./hidden";

/** A value as it is, with a code for everything hidden in it. Words of the
 * person are `said`, so they stand in quotes and in the font for reading. */
export function Exact({ text, said = false }: { text: string; said?: boolean }) {
  if (text === "") return <span className="exact-empty">empty</span>;
  const value = <bdi className={said ? "exact-value" : "exact exact-value"}>{withCodes(text)}</bdi>;
  return said ? <q>{value}</q> : value;
}

/** A sentence of Sneck. The name of a file in it can bring something hidden
 * along, so it gets its codes too. */
export function Told({ text }: { text: string }) {
  return <bdi className="exact-value">{withCodes(text)}</bdi>;
}

/** The text with a code for every hidden character. */
export function withCodes(text: string): ReactNode[] {
  return exactPieces(text).map((piece, index) =>
    piece.kind === "text" ? (
      <Fragment key={index}>{piece.text}</Fragment>
    ) : (
      <span key={index} className="exact-code">
        {piece.code}
      </span>
    ),
  );
}
