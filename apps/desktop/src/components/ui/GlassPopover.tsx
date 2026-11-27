import { useEffect, useRef, type ReactNode } from "react";

interface GlassPopoverProps {
  open: boolean;
  onClose: () => void;
  trigger: ReactNode;
  children: ReactNode;
  align?: "left" | "right";
}

export function GlassPopover({
  open,
  onClose,
  trigger,
  children,
  align = "right",
}: GlassPopoverProps) {
  const wrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (ev: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(ev.target as Node)) {
        onClose();
      }
    };
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") onClose();
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [open, onClose]);

  return (
    <div ref={wrapRef} className="popover-wrap">
      {trigger}
      {open && (
        <div className={`glass-popover glass-floating align-${align}`} role="menu">
          {children}
        </div>
      )}
    </div>
  );
}
