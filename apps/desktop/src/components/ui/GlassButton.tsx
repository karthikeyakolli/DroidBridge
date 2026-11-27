import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";

export type GlassButtonVariant = "primary" | "secondary" | "tertiary" | "danger";

interface GlassButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: GlassButtonVariant;
  loading?: boolean;
  icon?: ReactNode;
}

export const GlassButton = forwardRef<HTMLButtonElement, GlassButtonProps>(
  function GlassButton(
    {
      variant = "secondary",
      loading = false,
      icon,
      children,
      className = "",
      disabled,
      type = "button",
      ...rest
    },
    ref,
  ) {
    const classes = [
      "btn",
      `btn-${variant}`,
      loading ? "is-loading" : "",
      className,
    ]
      .filter(Boolean)
      .join(" ");

    return (
      <button
        ref={ref}
        type={type}
        className={classes}
        disabled={disabled || loading}
        aria-busy={loading || undefined}
        {...rest}
      >
        {icon && <span className="btn-icon-slot" aria-hidden="true">{icon}</span>}
        {children}
      </button>
    );
  },
);
