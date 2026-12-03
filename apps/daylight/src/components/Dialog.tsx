import { useEffect, useRef, type ReactNode } from "react";

export interface DialogProps {
  title: string;
  children: ReactNode;
  onClose: () => void;
  /** Accessible name for the panel. */
  labelledBy?: string;
}

export function Dialog({ title, children, onClose }: DialogProps) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    ref.current?.querySelector<HTMLElement>("button, input, textarea")?.focus();
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="dialog" role="presentation">
      <button type="button" className="dialog__scrim" aria-label="Close" onClick={onClose} />
      <div ref={ref} className="dialog__panel" role="dialog" aria-modal="true" aria-label={title}>
        <h3>{title}</h3>
        {children}
      </div>
    </div>
  );
}
