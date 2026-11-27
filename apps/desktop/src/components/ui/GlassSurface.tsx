import type { HTMLAttributes, ReactNode } from "react";

export type GlassMaterial = "regular" | "clear" | "floating" | "subtle";
export type GlassPadding = "none" | "compact" | "standard" | "large";
export type GlassRadius = "compact" | "standard" | "panel" | "modal" | "sidebar";

interface GlassSurfaceProps extends HTMLAttributes<HTMLDivElement> {
  material?: GlassMaterial;
  padding?: GlassPadding;
  radius?: GlassRadius;
  as?: "div" | "section" | "aside";
  children: ReactNode;
}

export function GlassSurface({
  material = "regular",
  padding = "standard",
  radius = "standard",
  as = "div",
  className = "",
  children,
  ...rest
}: GlassSurfaceProps) {
  const Tag = as;
  const classes = [
    "glass-surface",
    `glass-${material}`,
    padding !== "none" ? `pad-${padding}` : "",
    `rad-${radius}`,
    className,
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <Tag className={classes} {...rest}>
      {children}
    </Tag>
  );
}
