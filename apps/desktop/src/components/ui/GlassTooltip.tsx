import type { ReactNode } from "react";

interface GlassTooltipProps {
  content: string;
  children: ReactNode;
}

export function GlassTooltip({ content, children }: GlassTooltipProps) {
  return (
    <span className="tooltip-anchor">
      {children}
      <span className="glass-tooltip glass-floating" role="tooltip">
        {content}
      </span>
    </span>
  );
}
