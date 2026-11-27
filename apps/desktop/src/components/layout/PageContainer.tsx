import type { ReactNode } from "react";

interface PageContainerProps {
  children: ReactNode;
  fullBleed?: boolean;
}

export function PageContainer({ children, fullBleed = false }: PageContainerProps) {
  return (
    <div className={`page-container ${fullBleed ? "is-full-bleed" : ""}`}>
      {children}
    </div>
  );
}
