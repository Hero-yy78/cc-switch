import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { CodexCardUsage } from "@/components/providers/CodexCardUsage";
import { createTestQueryClient } from "../utils/testQueryClient";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ i18n: { language: "zh" } }),
}));

it("separates local totals, missing identities and accounts without details", () => {
  const client = createTestQueryClient();
  client.setQueryData(["codex-card-usage"], {
    native: { tokens: 1200, usd: 2.123, unpriced: 1, records: 3 },
    team: { tokens: 30, usd: 0.001, unpriced: 0, records: 1 },
    empty: { tokens: 0, usd: 0, unpriced: 0, records: 0 },
  });
  render(
    <QueryClientProvider client={client}>
      {["native", "team", "empty", "unknown"].map((id) => (
        <CodexCardUsage accountId={id} key={id} />
      ))}
    </QueryClientProvider>,
  );
  expect(screen.getByText("1,200").closest("button")).toHaveTextContent(
    "$2.12（部分）",
  );
  expect(screen.getByText("30").closest("button")).toHaveTextContent("<$0.01");
  expect(screen.getByText("本机暂无匹配明细")).toBeVisible();
  expect(screen.getByText("本机用量不可用")).toBeVisible();
});
