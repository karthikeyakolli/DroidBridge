import { ChevronDown } from "lucide-react";
import { forwardRef, type SelectHTMLAttributes } from "react";

interface GlassSelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  label?: string;
}

export const GlassSelect = forwardRef<HTMLSelectElement, GlassSelectProps>(
  function GlassSelect({ label, id, className = "", children, ...rest }, ref) {
    return (
      <div className="field-group">
        {label && (
          <label className="field-label" htmlFor={id}>
            {label}
          </label>
        )}
        <div className="select-wrap">
          <select
            ref={ref}
            id={id}
            className={`input glass-select ${className}`.trim()}
            {...rest}
          >
            {children}
          </select>
          <ChevronDown size={14} className="select-chevron" aria-hidden="true" />
        </div>
      </div>
    );
  },
);
