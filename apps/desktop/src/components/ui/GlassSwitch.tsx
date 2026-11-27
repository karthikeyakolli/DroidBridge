interface GlassSwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  description?: string;
  disabled?: boolean;
  id?: string;
}

export function GlassSwitch({
  checked,
  onChange,
  label,
  description,
  disabled = false,
  id,
}: GlassSwitchProps) {
  return (
    <div className={`switch-row ${disabled ? "is-disabled" : ""}`}>
      <div className="switch-copy">
        <label htmlFor={id} className="switch-label">
          {label}
        </label>
        {description && <div className="switch-desc">{description}</div>}
      </div>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        disabled={disabled}
        className={`glass-switch ${checked ? "on" : ""}`}
        onClick={() => onChange(!checked)}
      >
        <span className="glass-switch-thumb" />
      </button>
    </div>
  );
}
