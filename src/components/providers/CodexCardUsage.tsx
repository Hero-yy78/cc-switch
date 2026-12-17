import { invoke } from "@tauri-apps/api/core";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";

interface CardUsage {
  tokens: number;
  usd: number;
  unpriced: number;
  records: number;
}

export function CodexCardUsage({ accountId }: { accountId: string }) {
  const { i18n } = useTranslation();
  // All visible cards share a single local query. No account data goes online.
  const { data, isError, isPending, refetch } = useQuery({
    queryKey: ["codex-card-usage"],
    queryFn: () => invoke<Record<string, CardUsage>>("get_codex_card_usage"),
    staleTime: 15000,
    refetchInterval: 60000,
    retry: false,
  });
  const usage = data?.[accountId];
  const zh = i18n.language?.startsWith("zh");
  const unavailable = zh ? "本机用量不可用" : "Local usage unavailable";
  if (isPending) return null;
  if (!usage || isError || !usage.records) {
    return (
      <button
        type="button"
        className="mt-1 text-caption text-fg-3 hover:text-fg-1"
        onClick={(e) => {
          e.stopPropagation();
          void refetch();
        }}
      >
        {!usage || isError
          ? unavailable
          : zh
            ? "本机暂无匹配明细"
            : "No matching local records"}
      </button>
    );
  }
  const amount =
    usage.usd === 0 && usage.unpriced
      ? "—"
      : usage.usd > 0 && usage.usd < 0.01
        ? "<$0.01"
        : "$" + usage.usd.toFixed(2);
  const tokens = usage.tokens.toLocaleString(i18n.language);
  const hint = zh
    ? "本机已同步明细，按会话创建者与工作区归属，跨账号续聊可能有偏差。按模型价格估算，非账单。"
    : "Synced local details attributed to the thread creator and workspace. Shared threads may differ. Estimated model cost, not billed charges.";
  return (
    <button
      type="button"
      onClick={(e) => {
        e.stopPropagation();
        void refetch();
      }}
      className="mt-1 flex max-w-full flex-wrap gap-x-2 text-start text-caption tabular-nums text-fg-2 hover:text-fg-1"
      title={
        hint +
        "\n" +
        (zh
          ? `共 ${usage.records} 条，${usage.unpriced} 条金额为零或缺失。点击刷新。`
          : `${usage.records} records, ${usage.unpriced} zero or missing costs. Click to refresh.`)
      }
    >
      <span>
        {zh ? "本机" : "Local"}{" "}
        <strong className="font-medium text-fg-1">{tokens}</strong> Tokens
      </span>
      <span>
        {zh ? "估算" : "Est."}{" "}
        <strong className="font-medium text-fg-1">{amount}</strong>
        {usage.unpriced > 0 && (zh ? "（部分）" : " (partial)")}
      </span>
    </button>
  );
}
