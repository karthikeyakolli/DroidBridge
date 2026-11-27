import { forwardRef, type InputHTMLAttributes } from "react";

interface GlassInputProps extends InputHTMLAttributes<HTMLInputElement> {
  label?: string;
  mono?: boolean;
  hint?: string;
}

export const GlassInput = forwardRef<HTMLInputElement, GlassInputProps>(
  function GlassInput(
    { label, mono = false, hint, id, className = "", ...rest },
    ref,
  ) {
    return (
      <div className="field-group">
        {label && (
          <label className="field-label" htmlFor={id}>
            {label}
          </label>
        )}
        <input
          ref={ref}
          id={id}
          className={`input ${mono ? "mono" : ""} ${className}`.trim()}
          {...rest}
        />
        {hint && <span className="field-hint">{hint}</span>}
      </div>
    );
  },
);
