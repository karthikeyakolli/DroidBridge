interface GlassSliderProps {
  id?: string;
  label: string;
  valueDisplay?: string;
  min: number;
  max: number;
  step: number;
  value: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}

export function GlassSlider({
  id,
  label,
  valueDisplay,
  min,
  max,
  step,
  value,
  disabled = false,
  onChange,
}: GlassSliderProps) {
  return (
    <div className="field-group">
      <div className="slider-header">
        <label className="field-label" htmlFor={id}>
          {label}
        </label>
        {valueDisplay && <span className="slider-readout tabular mono">{valueDisplay}</span>}
      </div>
      <input
        id={id}
        className="glass-slider"
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </div>
  );
}
