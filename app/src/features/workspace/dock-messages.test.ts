import { describe, expect, it } from "vitest";

import i18n from "@/i18n";

import { dockMessages } from "./dock-messages";

describe("dockMessages", () => {
  const messages = dockMessages(i18n.t);

  it("phrases the announcements in full sentences", () => {
    expect(messages.panelClosed("Trace")).toBe("Trace closed");
    expect(messages.closeTab("Filters")).toBe("Close Filters");
  });

  it("says where a moved panel lands", () => {
    expect(messages.moveCommitted("Fixed view", "Trace", "bottom")).toBe(
      "Fixed view moved below Trace.",
    );
    expect(messages.movePickEdge("center", "Trace")).toBe(
      "Drop as a tab of Trace. Arrows to change, Enter to confirm, Escape to go back.",
    );
  });
});
