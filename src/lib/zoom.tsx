import { createContext, useContext, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";

/** What the preview does when asked to zoom. */
interface Moves {
  to: (v: number) => void;
  by: (k: number) => void;
  fit: () => void;
}

/** Zoom 1 = the size it prints. */
interface Zoom extends Moves {
  value: number;
  set: (v: number) => void;
  bind: (moves: Moves) => void;
}

const Context = createContext<Zoom | null>(null);
/** Never changes, so asking to zoom does not redraw whoever asks. */
const MovesContext = createContext<Moves | null>(null);

export const clampZoom = (v: number) => Math.min(8, Math.max(0.1, v));

export function ZoomProvider({ children }: { children: ReactNode }) {
  const [value, set] = useState(1);
  const moves = useRef<Moves>(null);
  const actions = useMemo(
    () => ({
      set,
      to: (v: number) => moves.current?.to(v),
      by: (k: number) => moves.current?.by(k),
      fit: () => moves.current?.fit(),
      bind: (m: Moves) => {
        moves.current = m;
      },
    }),
    [],
  );
  const zoom = useMemo(() => ({ value, ...actions }), [value, actions]);
  return (
    <MovesContext value={actions}>
      <Context value={zoom}>{children}</Context>
    </MovesContext>
  );
}

export function useZoomMoves() {
  const z = useContext(MovesContext);
  if (!z) throw new Error("useZoomMoves needs ZoomProvider");
  return z;
}

export function useZoom() {
  const z = useContext(Context);
  if (!z) throw new Error("useZoom needs ZoomProvider");
  return z;
}
