import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  label: string;
  size?: "md" | "sm";
  active?: boolean;
  variant?: "secondary" | "tertiary" | "danger" | "primary";
  children: ReactNode;
}

export const IconButton = forwardRef<HTMLButtonElement, IconButtonProps>(
  function IconButton(
    {
      label,
      size = "md",
      active = false,
      variant = "secondary",
      className = "",
      type = "button",
      title,
      children,
      ...rest
    },
    ref,
  ) {
    const classes = [
      "icon-btn",
      `icon-btn-${size}`,
      `btn-${variant}`,
      active ? "is-active" : "",
      className,
    ]
      .filter(Boolean)
      .join(" ");

    return (
      <button
        ref={ref}
        type={type}
        className={classes}
        aria-label={label}
        title={title ?? label}
        {...rest}
      >
        {children}
      </button>
    );
  },
);
