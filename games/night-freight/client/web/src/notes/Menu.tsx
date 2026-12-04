/**
 * CellAdd: the "＋ job" / "＋ trip" button of a grid cell and the floating menu it opens.
 *
 * Owns the open state of one menu, its placement (a fixed-position panel beside
 * the button, kept inside the window, so a scrolling grid never clips it) and its
 * dismissal (outside click, Escape, scrolling or resizing). Knows nothing about
 * the game: callers pass the menu body as a function of `close`, and may rely on
 * the body being unmounted, with its local state, whenever the menu closes.
 */
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

/** Props of `CellAdd`. */
export interface CellAddProps {
  /** Visible text of the button. */
  label: string;
  /**
   * Whether the cell already holds something. An inline button is always visible and sits
   * below that content, where it is easy to see and click; a button of an empty cell fills
   * the cell and appears when the pointer is over it.
   */
  inline?: boolean;
  /** Accessible name that says where the new entry would go. */
  ariaLabel: string;
  disabled?: boolean;
  /** Renders the menu body; call `close` after the player has chosen. */
  children: (close: () => void) => ReactNode;
}

/** The add button of a cell (visible below the content, or over an empty cell on hover) and its menu. */
export function CellAdd({ label, inline, ariaLabel, disabled, children }: CellAddProps) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<{ left: number; top: number } | null>(null);

  // Place the panel under the button, flipping above it or sliding left when it would leave the window.
  useLayoutEffect(() => {
    if (!open || !button.current || !panel.current) { setAt(null); return; }
    const b = button.current.getBoundingClientRect();
    const p = panel.current.getBoundingClientRect();
    const left = Math.max(8, Math.min(b.left + 6, window.innerWidth - p.width - 8));
    const below = b.top + 26;
    const top = below + p.height <= window.innerHeight - 8 ? below : Math.max(8, Math.min(b.bottom - 26 - p.height, window.innerHeight - p.height - 8));
    setAt({ left, top });
  }, [open]);

  // Dismiss on outside click, Escape, scroll elsewhere or resize.
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => {
      const t = e.target as Node;
      if (!panel.current?.contains(t) && !button.current?.contains(t)) setOpen(false);
    };
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") { setOpen(false); button.current?.focus(); } };
    const scroll = (e: Event) => { if (!panel.current?.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("pointerdown", away);
    document.addEventListener("keydown", key);
    document.addEventListener("scroll", scroll, true);
    const resize = () => setOpen(false);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("resize", resize);
      document.removeEventListener("pointerdown", away);
      document.removeEventListener("keydown", key);
      document.removeEventListener("scroll", scroll, true);
    };
  }, [open]);

  return (
    <>
      <button ref={button} type="button" className={`nf-addb${inline ? " inline" : ""}${open ? " open" : ""}`} disabled={disabled}
        aria-label={ariaLabel} aria-haspopup="true" aria-expanded={open} onClick={() => setOpen(!open)}>{label}</button>
      {open && createPortal(
        <div ref={panel} className="nf-menu" role="menu" style={{ left: at?.left ?? 0, top: at?.top ?? 0, visibility: at ? "visible" : "hidden" }}>
          {children(() => { setOpen(false); button.current?.focus(); })}
        </div>,
        document.body
      )}
    </>
  );
}
