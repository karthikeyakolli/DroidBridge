import type { ReactNode } from "react";

export type StatusTone = "ok" | "warn" | "err" | "idle" | "accent";

interface StatusIndicatorProps {
  tone?: StatusTone;
  label: ReactNode;
  showDot?: boolean;
  mono?: boolean;
  icon?: ReactNode;
}

export function StatusIndicator({
  tone = "idle",
  label,
  showDot = false,
  mono = false,
  icon,
}: StatusIndicatorProps) {
  return (
    <span className={`badge ${tone === "idle" ? "" : tone} ${mono ? "mono tabular" : ""}`.trim()}>
      {showDot && <span className={`status-dot ${tone === "accent" ? "ok" : tone}`} aria-hidden="true" />}
      {icon && <span className="badge-icon" aria-hidden="true">{icon}</span>}
      <span>{label}</span>
    </span>
  );
}
