import type { Permission, Problem } from "@sneck/contracts";
import type { Surroundings } from "./system";

export interface Explained {
  title: string;
  /** What it means for the person, such as whether anything left first. */
  detail?: string;
  /** False if a second try could do the same thing twice, or cannot help. */
  mayRetry: boolean;
  permission?: Permission;
  /** Nothing is wrong, for example when the Trash is already empty. */
  isPlain: boolean;
}

/** The words for a problem. The launcher sends no words for most of them. */
export function explain(problem: Problem, surroundings: Surroundings): Explained {
  const words = wordsFor(problem, surroundings);
  // An extension can send an empty message, and an error always has a title.
  return words.title.trim() === "" ? { ...words, title: "This did not work" } : words;
}

function wordsFor(problem: Problem, surroundings: Surroundings): Explained {
  switch (problem.code) {
    case "changed":
      return retry("This changed, so nothing was done", "Look at it again before you go on.");
    case "invalid-input":
      return final(problem.message);
    case "nothing-to-do":
      return { ...final(problem.message), isPlain: true };
    case "unsupported":
    case "blocked":
      return final(problem.message, "Nothing was changed.");
    case "permission-missing": {
      const name = permissionName(problem.permission, surroundings.version);
      const app = problem.app ? ` for ${problem.app.name}` : "";
      return {
        ...retry(`This needs the permission ${name}${app}`, "Nothing was changed."),
        permission: problem.permission,
      };
    }
    case "failed":
      return happened(problem.message, problem.may_have_happened);
    case "cancelled":
      return { ...final("This was stopped"), isPlain: true };
    case "timed-out":
      return happened("This took too long and was stopped", problem.may_have_happened);
    case "network":
      return retry(
        problem.message,
        problem.sent
          ? `The request had already left for ${problem.host}.`
          : `Nothing left for ${problem.host}.`,
      );
    case "not-approved":
      return retry(notApproved[problem.reason], "Nothing was done.");
    case "storage":
      return storage(problem.reason);
    case "bad-message":
      return final("Two parts of Sneck did not understand each other", problem.message);
    case "too-large":
      return final("This is too large to handle", "Nothing was changed.");
    case "wrong-version":
      return final("Two parts of Sneck have different versions", "Quit Sneck and start it again.");
  }
}

const notApproved = {
  missing: "Nobody approved this",
  "held-too-short": "Hold it until the bar is full",
  "too-early": "That was too early. Look at it and press again",
  expired: "This approval is too old",
  "other-call": "This is not what was approved",
  "other-step": "This approval belongs to another step",
};

function storage(reason: Extract<Problem, { code: "storage" }>["reason"]): Explained {
  switch (reason.why) {
    case "locked":
      return retry("Your saved data is locked", "Search and actions go on without it.");
    case "gone":
      return final("Your saved data is gone", "Search and actions go on without it.");
    case "newer":
      return final(
        "Your saved data comes from a newer version of Sneck",
        "This version leaves it alone. Update Sneck to use it.",
      );
    case "damaged":
      return final("Your saved data is damaged", "The file was left as it is.");
    case "disk-full":
      return retry("The disk is full", "Nothing was saved. Make room first.");
    case "outdated":
      return retry("This was changed in the meantime", "Nothing was saved.");
    case "failed":
      return retry(reason.message, "Nothing was saved.");
  }
}

function retry(title: string, detail: string): Explained {
  return { title, detail, mayRetry: true, isPlain: false };
}

function final(title: string, detail?: string): Explained {
  return { title, ...(detail ? { detail } : {}), mayRetry: false, isPlain: false };
}

function happened(title: string, mayHaveHappened: boolean): Explained {
  return mayHaveHappened
    ? final(title, "It may have happened all the same. Look before you try again.")
    : retry(title, "Nothing was changed.");
}

/** The name in System Settings, which `Permission::name` in crates/contracts
 * holds too. */
export function permissionName(
  permission: Permission,
  [major, minor]: readonly [number, number],
): string {
  switch (permission) {
    case "accessibility":
      if (major < 27) return "Accessibility";
      return major === 27 && minor < 3
        ? "Device Control and Data Access"
        : "System & App Protection Override";
    case "automation-finder":
      return "Automation (Finder)";
    case "automation-login-window":
      return "Automation (loginwindow)";
    case "automation-system-events":
      return "Automation (System Events)";
    case "clipboard":
      return "Paste from Other Apps";
    case "files-and-folders":
      return "Files & Folders";
    case "screen-recording":
      return "Screen & System Audio Recording";
    case "notifications":
      return "Notifications";
  }
}
