import { expect, it } from "vitest";
import {
  attachMessageReply,
  attachSelection,
  parseSelectionAttachment,
  replaceUserVisibleText,
} from "./selectionAttachment";

it("restores the quoted message and keeps the quote intact when editing a reply", () => {
  const target = { id: "task/早班", text: "提前半小时" };
  const sent = attachSelection(attachMessageReply("提前", target), "周日");
  expect(parseSelectionAttachment(sent)).toMatchObject({
    message: "提前",
    reply: target,
    selection: "周日",
  });
  expect(parseSelectionAttachment(replaceUserVisibleText(sent, "提前十分钟"))).toMatchObject({
    message: "提前十分钟",
    reply: target,
    selection: "周日",
  });
});
