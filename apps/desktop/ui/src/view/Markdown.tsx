import { type MarkdownPicture, PICTURE_SCHEME } from "@sneck/contracts";
import { Square, SquareCheck } from "lucide-react";
import { type CSSProperties, Fragment, type ReactNode, useMemo } from "react";
import { Icon } from "../kit/Icon";
import { LeaveLink } from "../kit/Leave";
import { type Block, type Inline, readMarkdown } from "./readMarkdown";
import { PictureView } from "./Pictures";

interface Context {
  /** What the text names by a number and not by an address on the web. */
  pictures: readonly MarkdownPicture[];
  /** Pictures are fetched and not shown as links. */
  loadsPictures: boolean;
  onLink: (url: string) => void;
}

export function Markdown({ text, ...context }: { text: string } & Context) {
  const blocks = useMemo(() => readMarkdown(text), [text]);
  return <div className="markdown">{drawBlocks(blocks, context)}</div>;
}

function drawBlocks(blocks: Block[], context: Context): ReactNode[] {
  return blocks.map((block, index) => (
    <Fragment key={index}>{drawBlock(block, context)}</Fragment>
  ));
}

function drawBlock(block: Block, context: Context): ReactNode {
  switch (block.kind) {
    case "heading": {
      // The view has the first heading, so those of the text start below it.
      const Heading = `h${Math.min(6, block.level + 1)}` as "h2";
      return <Heading data-level={Math.min(3, block.level)}>{draw(block.inline, context)}</Heading>;
    }
    case "paragraph":
      return <p>{draw(block.inline, context)}</p>;
    case "code":
      return (
        <pre className="exact" tabIndex={0} aria-label={`Code ${block.language}`.trim()}>
          <code>{block.text}</code>
        </pre>
      );
    case "quote":
      return <blockquote>{drawBlocks(block.blocks, context)}</blockquote>;
    case "rule":
      return <hr className="divider" />;
    case "list": {
      const items = block.items.map((item, index) => (
        <li
          key={index}
          data-task={item.done !== undefined || undefined}
          data-mark={block.ordered ? `${block.start + index}.` : "\u2022"}
        >
          {item.done !== undefined && (
            <span className="markdown-task">
              <Icon of={item.done ? SquareCheck : Square} />
              <span className="unseen">{item.done ? "Done:" : "Not done:"}</span>
            </span>
          )}
          <div className="markdown-item">{drawBlocks(item.blocks, context)}</div>
        </li>
      ));
      return block.ordered ? (
        <ol start={block.start} role="list">
          {items}
        </ol>
      ) : (
        <ul role="list">{items}</ul>
      );
    }
    case "table":
      return (
        <div className="table-frame" tabIndex={0} role="region" aria-label="Table">
          <table className="table">
            <thead>
              <tr>
                {block.head.map((cell, column) => (
                  <th key={column} scope="col" style={alignStyle(block.align[column])}>
                    {draw(cell, context)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {block.rows.map((row, index) => (
                <tr key={index}>
                  {row.map((cell, column) => (
                    <td key={column} style={alignStyle(block.align[column])}>
                      {draw(cell, context)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
  }
}

function alignStyle(align: CSSProperties["textAlign"]): CSSProperties | undefined {
  return align && align !== "start" ? { textAlign: align } : undefined;
}

function draw(inline: Inline[], context: Context): ReactNode[] {
  return inline.map((part, index) => <Fragment key={index}>{drawInline(part, context)}</Fragment>);
}

/** The number in `sneck-picture:/0`. Such an address is never loaded and never
 * opened, whatever stands in it. */
const isNumbered = (url: string) => url.toLowerCase().startsWith(`${PICTURE_SCHEME}:`);
const numberIn = (url: string) => Number(/^[^:]+:\/(\d{1,9})$/.exec(url)?.[1]);

const noWords = "A picture without a description";

function drawInline(part: Inline, context: Context): ReactNode {
  switch (part.kind) {
    case "text":
      return part.text;
    case "strong":
      return <strong>{draw(part.inline, context)}</strong>;
    case "emphasis":
      return <em>{draw(part.inline, context)}</em>;
    case "deleted":
      return <del>{draw(part.inline, context)}</del>;
    case "code":
      return <code className="exact">{part.text}</code>;
    case "break":
      return <br />;
    case "link": {
      if (isNumbered(part.url)) return draw(part.inline, context);
      const words = wordsOf(part.inline);
      return (
        <LeaveLink
          text={words === part.url ? part.url : draw(part.inline, context)}
          address={part.url}
          onPress={() => context.onLink(part.url)}
        />
      );
    }
    case "image":
      if (isNumbered(part.url)) {
        const picture = context.pictures[numberIn(part.url)];
        if (!picture) return part.words || noWords;
        return <PictureView large words={part.words || noWords} picture={picture} size={picture} />;
      }
      return context.loadsPictures ? (
        <PictureView
          large
          words={part.words || noWords}
          picture={{ source: { from: "web", url: part.url }, shape: "plain" }}
        />
      ) : (
        <LeaveLink
          text={part.words || "Picture"}
          address={part.url}
          onPress={() => context.onLink(part.url)}
        />
      );
  }
}

function wordsOf(inline: Inline[]): string {
  return inline
    .map((part) => {
      if (part.kind === "text" || part.kind === "code") return part.text;
      return "inline" in part ? wordsOf(part.inline) : "";
    })
    .join("");
}
