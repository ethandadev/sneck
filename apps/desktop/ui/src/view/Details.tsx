import type { Mark, Node } from "@sneck/contracts";
import { Fragment, type ReactNode } from "react";
import { LeaveLink } from "../kit/Leave";
import { Notice } from "../kit/Message";
import { Skeleton } from "../kit/State";
import { Drawing } from "./Drawings";
import { Markdown } from "./Markdown";
import { PictureView, tinted } from "./Pictures";
import { useView } from "./tools";
import { childrenOf, type NodeOf } from "./tree";

/** A page to read, or the pane beside a list. */
export function DetailPage({ node, pane = false }: { node: NodeOf<"detail">; pane?: boolean }) {
  const { model, openLink } = useView();
  const parts = childrenOf(model.nodes, node).filter((child) => child.kind !== "action-panel");
  const facts = parts.filter((child) => child.kind === "metadata");
  const others = parts.filter((child) => child.kind !== "metadata");
  const isEmpty = !node.markdown && parts.length === 0;
  return (
    <div className={pane ? "detail detail-pane" : "detail"} data-facts={facts.length > 0 || undefined}>
      {(!isEmpty || node.loading) && (
        <div className="detail-text">
          {node.markdown && (
            <Markdown
              text={node.markdown}
              pictures={node.pictures}
              loadsPictures={node.loads_pictures}
              onLink={openLink}
            />
          )}
          {others.map((child) => (
            <Part key={child.id} node={child} />
          ))}
          {node.loading && <Skeleton shape="text" count={node.markdown ? 2 : 6} />}
        </div>
      )}
      {facts.map((child) => (
        <Part key={child.id} node={child} />
      ))}
      {isEmpty && !node.loading && <p className="quiet">There is nothing to read here.</p>}
    </div>
  );
}

/** Anything that only shows something. */
export function Part({ node }: { node: Node }): ReactNode {
  const { model } = useView();
  switch (node.kind) {
    case "exact-text":
      return <Exact node={node} />;
    case "notice":
      return <Notice tone={node.tone}>{node.text}</Notice>;
    case "divider":
      return <hr className="divider" />;
    case "drawing":
      return (
        <figure className="drawing">
          <Drawing
            name={node.name}
            values={node.values}
            onResult={
              node.on_result
                ? (value) => model.use(node.on_result as string, { kind: "value", value })
                : undefined
            }
          />
          <figcaption>{node.words}</figcaption>
        </figure>
      );
    case "metadata":
      return <Facts node={node} />;
    case "detail":
      return <DetailPage node={node} />;
    case "form-text":
      return (
        <div className="form-text">
          {node.title && <h2 className="small-title">{node.title}</h2>}
          <p>{node.text}</p>
        </div>
      );
    default:
      return null;
  }
}

/** A text exactly as it is. Its marked parts are named under it. */
function Exact({ node }: { node: NodeOf<"exact-text"> }) {
  const labels = [...new Map(node.marks.map((mark) => [`${mark.tone}:${mark.label}`, mark])).values()];
  return (
    <figure className="exact-text">
      {node.label && <figcaption className="field-label">{node.label}</figcaption>}
      <pre
        className={node.monospaced ? "exact exact-frame" : "exact-frame"}
        tabIndex={0}
        role="region"
        aria-label={node.label ?? "Text"}
      >
        {node.text === "" ? <span className="quiet">Nothing</span> : withMarks(node.text, node.marks)}
      </pre>
      {labels.length > 0 && (
        <ul className="exact-legend">
          {labels.map((mark) => (
            <li key={`${mark.tone}:${mark.label}`}>
              <span className="mark" data-tone={mark.tone}>
                {mark.label}
              </span>
            </li>
          ))}
        </ul>
      )}
    </figure>
  );
}

/** Cuts the text where a mark starts or ends. Of marks inside each other the
 * inner one is drawn, which is the one that starts last. */
export function withMarks(text: string, marks: readonly Mark[]): ReactNode[] {
  const cuts = new Set([0, text.length]);
  for (const { start, end } of marks) {
    cuts.add(Math.min(start, text.length));
    cuts.add(Math.min(end, text.length));
  }
  const places = [...cuts].sort((a, b) => a - b);
  return places.slice(0, -1).map((start, index) => {
    const end = places[index + 1] ?? text.length;
    const mark = marks.findLast((one) => one.start <= start && one.end >= end && one.end > one.start);
    const piece = text.slice(start, end);
    if (!mark) return <Fragment key={start}>{piece}</Fragment>;
    return (
      <mark key={start} className="mark" data-tone={mark.tone} title={mark.label}>
        {piece}
        {marks.some((one) => one === mark && one.end === end) && (
          <span className="unseen"> ({mark.label})</span>
        )}
      </mark>
    );
  });
}

/** Facts with a label each. */
function Facts({ node }: { node: Node }) {
  const { model, openLink } = useView();
  return (
    <dl className="facts">
      {childrenOf(model.nodes, node).map((fact) => {
        switch (fact.kind) {
          case "divider":
            return (
              <div key={fact.id} role="presentation">
                <hr className="divider" />
              </div>
            );
          case "metadata-text":
            return (
              <div key={fact.id} className="fact">
                <dt>{fact.label}</dt>
                <dd {...tinted(fact.tint)}>
                  {fact.picture && <PictureView picture={fact.picture} />}
                  <span className="fact-words">{fact.text}</span>
                </dd>
              </div>
            );
          case "metadata-link":
            return (
              <div key={fact.id} className="fact">
                <dt>{fact.label}</dt>
                <dd>
                  <LeaveLink
                    text={fact.text}
                    address={fact.url}
                    onPress={() => openLink(fact.url)}
                  />
                </dd>
              </div>
            );
          case "metadata-tags":
            return (
              <div key={fact.id} className="fact">
                <dt>{fact.label}</dt>
                <dd className="tags">
                  {childrenOf(model.nodes, fact).map(
                    (tag) => tag.kind === "tag" && <TagView key={tag.id} node={tag} />,
                  )}
                </dd>
              </div>
            );
          default:
            return null;
        }
      })}
    </dl>
  );
}

function TagView({ node }: { node: NodeOf<"tag"> }) {
  const { model } = useView();
  const content = (
    <>
      {node.picture && <PictureView picture={node.picture} />}
      {node.text && <span>{node.text}</span>}
    </>
  );
  const handler = node.on_press;
  if (!handler) {
    return (
      <span className="tag" {...tinted(node.tint)}>
        {content}
      </span>
    );
  }
  return (
    <button
      type="button"
      tabIndex={0}
      className="tag tag-button"
      {...tinted(node.tint)}
      aria-busy={model.working.has(handler) || undefined}
      onClick={() => {
        if (!model.working.has(handler)) model.use(handler, { kind: "none" });
      }}
    >
      {content}
      {!node.text && <span className="unseen">Tag without a name</span>}
    </button>
  );
}
