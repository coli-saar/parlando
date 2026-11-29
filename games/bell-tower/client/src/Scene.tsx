/**
 * The SVG cross-section of the current chamber and its direct-manipulation controls.
 *
 * The component owns only interaction state (which hotspot is hovered, focused or showing its
 * menu) and the measured display scale. It asks `buildModel` what exists and where, asks
 * `useScenePlayer` for the animated pose and effects of this frame, and draws everything with the
 * components of `Art.tsx`. Every hotspot that stands for at least one server-listed action is a
 * keyboard-focusable SVG button: a lone action runs on click, several open a radial menu of
 * pictograms, and hovering or focusing shows what would happen as a pictogram badge. It relies on
 * the parent to pass `enabled` and to receive back exactly the `Choice.action` objects it was
 * given; it decides no legality itself and shows no text.
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import type { GameTransition } from "@coli-saar/parlando-client/react";
import type { Action, Choice, EndId, Observation, PlaceKey, View } from "./game";
import { Bell, Coil, Defs, Figure, LoadGlyph, Plaque, RailingInset, RopeStroke, Tag, Wheel, ropePath } from "./Art";
import { HEIGHT, LAYOUTS, WIDTH, type Layout, type Pt, type Rect } from "./layouts";
import { useScenePlayer, whipPoint, type Fx } from "./motion";
import { ActionGlyph } from "./Pictograms";
import { buildModel, key, LOAD_HALF, rimPoint, type Hotspot, type SceneModel } from "./sceneModel";

interface SceneProps {
  view: View;
  /** The last transition the player perceived, whose observation (if any) is animated once. */
  transition: GameTransition<Observation> | null;
  enabled: boolean;
  act(action: Action): unknown;
}

/** A hotspot together with the server actions it triggers. */
interface Live { spot: Hotspot; choices: Choice[] }

/** Space-separated server labels for assistive technology. */
const describe = (choices: Choice[]) => choices.map((c) => c.label).join(". ");

/**
 * Measures how many scene units one CSS pixel covers, so that touch targets and icons keep a
 * usable physical size when the 800-unit-wide scene is shrunk onto a phone: icons, badges and
 * hit areas grow in scene units as the scene shrinks, while the art itself scales with the fit.
 */
function useUnit(ref: React.RefObject<SVGSVGElement | null>): number {
  const [unit, setUnit] = useState(1);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setUnit(Math.min(3, Math.max(0.6, WIDTH / Math.max(1, el.getBoundingClientRect().width))));
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return unit;
}

/** Grows a rectangle about its centre until it is at least `min` wide and tall. */
function atLeast(r: Rect, min: number): Rect {
  const w = Math.max(r.w, min), h = Math.max(r.h, min);
  return { x: r.x - (w - r.w) / 2, y: r.y - (h - r.h) / 2, w, h };
}

/** Pictogram badge shown over a hovered or focused hotspot: one icon, or a pill of several. */
function Badge({ rect, choices, unit }: { rect: Rect; choices: Choice[]; unit: number }) {
  const n = choices.length;
  const item = 30 * unit;
  const width = n === 1 ? 38 * unit : n * item + 8 * unit;
  const above = rect.y - 28 * unit > 4;
  const cy = above ? rect.y - 24 * unit : rect.y + rect.h + 24 * unit;
  const cx = Math.min(WIDTH - width / 2 - 4, Math.max(width / 2 + 4, rect.x + rect.w / 2));
  return (
    <g className="badge" transform={`translate(${cx} ${cy})`} pointerEvents="none">
      <rect x={-width / 2} y={-19 * unit} width={width} height={38 * unit} rx={19 * unit} />
      {choices.map((c, i) => (
        <g key={i} transform={`translate(${-width / 2 + (n === 1 ? 7 * unit : 4 * unit + i * item + 3 * unit)} ${-12 * unit * (n === 1 ? 1 : 0.9)}) scale(${unit * (n === 1 ? 1 : 0.9)})`}>
          <ActionGlyph action={c.action} target={c.target} />
        </g>
      ))}
    </g>
  );
}

/**
 * A radial menu of pictogram buttons around `at`. Arrow keys move between items, Enter or Space
 * picks, Escape closes; focus starts on the first item.
 */
function RadialMenu({ at, choices, unit, onPick, onClose }: { at: Pt; choices: Choice[]; unit: number; onPick(c: Choice): void; onClose(): void }) {
  const items = useRef<(SVGGElement | null)[]>([]);
  const r = 24 * unit;
  const n = choices.length;
  const full = n >= 4;
  const ring = Math.max(46 * unit, (n * (2 * r + 6 * unit)) / (2 * Math.PI));
  const down = at.y < ring + r + 8;
  const angles = choices.map((_, i) => {
    if (full) return -Math.PI / 2 + (i * 2 * Math.PI) / n;
    const spread = n === 1 ? 0 : (Math.PI / 3) * (i / (n - 1) - 0.5) * (n === 2 ? 1.2 : 2.2);
    return (down ? Math.PI / 2 : -Math.PI / 2) + spread;
  });
  const clampTo = (v: number, hi: number) => Math.min(hi - r - 4, Math.max(r + 4, v));
  useEffect(() => { items.current[0]?.focus(); }, []);
  const move = (from: number, step: number) => items.current[(from + step + n) % n]?.focus();
  const onKey = (i: number) => (ev: KeyboardEvent) => {
    if (ev.key === "ArrowRight" || ev.key === "ArrowDown") { ev.preventDefault(); move(i, 1); }
    else if (ev.key === "ArrowLeft" || ev.key === "ArrowUp") { ev.preventDefault(); move(i, -1); }
    else if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); onPick(choices[i]); }
    else if (ev.key === "Escape") { ev.preventDefault(); ev.stopPropagation(); onClose(); }
  };
  return (
    <g className="menu" role="menu">
      {choices.map((c, i) => {
        const x = clampTo(at.x + ring * Math.cos(angles[i]), WIDTH);
        const y = clampTo(at.y + ring * Math.sin(angles[i]), HEIGHT);
        return (
          <g
            key={i} ref={(el) => { items.current[i] = el; }} role="menuitem" tabIndex={0} aria-label={c.label}
            className="menu-item" transform={`translate(${x} ${y})`} onKeyDown={onKey(i)}
            onClick={(ev) => { ev.stopPropagation(); onPick(c); }}
          >
            <circle r={r} className="menu-disc" />
            <g transform={`translate(${-12 * unit * 1.25} ${-12 * unit * 1.25}) scale(${unit * 1.25})`}><ActionGlyph action={c.action} target={c.target} /></g>
          </g>
        );
      })}
    </g>
  );
}

/** Draws the rope, loads and tags from the animated pose. */
function Ropes({ layout, model, pose, fx }: { layout: Layout; model: SceneModel; pose: Record<string, number>; fx: Fx }) {
  const anchor = layout.beam.anchor;
  const over = pose.over ?? 0;
  const tagOf = (e: EndId): Pt | null => {
    const k = key.end(e);
    if (!(key.x(k) in pose)) return null;
    const base = { x: pose[key.x(k)], y: pose[key.y(k)] };
    const w = pose[`${k}.w`] ?? 0;
    const rim = w > 0 && "wheel" in pose ? rimPoint(layout, pose.wheel) : null;
    return rim ? { x: base.x + (rim.x - base.x) * w, y: base.y + (rim.y - base.y) * w } : base;
  };
  const wave = { amp: fx.tremble, phase: fx.phase };
  const strokes: ReactNode[] = [];
  const tags = model.ends.map((e) => ({ e, at: tagOf(e.end) })).filter((t): t is { e: typeof t.e; at: Pt } => t.at !== null);

  if (over > 0.01) {
    for (const t of tags) {
      const tip = { x: t.at.x + (anchor.x - t.at.x) * over, y: t.at.y + (anchor.y - t.at.y) * over };
      strokes.push(<RopeStroke key={`over${t.e.end}`} d={ropePath(t.at, tip, wave)} />);
    }
    if (model.hiddenEnd !== null && tags[0]) {
      const far = tags[0].e.place === layout.beam.top ? layout.beam.bottom : layout.beam.top;
      const spec = layout.places[far];
      if (spec) strokes.push(<RopeStroke key="stub" d={ropePath(anchor, { x: anchor.x + ((spec.x0 + spec.x1) / 2 - anchor.x) * 0.5, y: anchor.y + (spec.y - 40 - anchor.y) * 0.5 }, wave)} />);
    }
    if (over > 0.9) strokes.push(<ellipse key="wrap" cx={anchor.x} cy={anchor.y} rx={7} ry={4} className="wrap" />);
  }
  if (over < 0.99 && !model.coilForms && tags.length === 2) {
    const [a, b] = tags.map((t) => t.at);
    const spanned = tags.every((t) => t.e.tie === "farRing" || t.e.tie === "nearRing");
    const sag = spanned ? 6 : a.y === b.y && a.x !== b.x ? Math.min(34, Math.abs(a.x - b.x) * 0.14) : 18;
    strokes.push(<RopeStroke key="slack" d={ropePath(a, b, { sag, ...wave })} opacity={1 - over} />);
  }
  for (const l of model.loads) {
    const t = tags.find((x) => x.e.end === l.tiedTo);
    const lx = pose[key.x(key.load(l.load))], ly = pose[key.y(key.load(l.load))];
    if (t) strokes.push(<RopeStroke key={`load${l.load}`} d={ropePath(t.at, { x: lx, y: ly - LOAD_HALF[l.load] + 2 })} />);
  }
  return <g className="rope">{strokes}</g>;
}

/** A rope end whipping off the beam: a travelling, rippling piece of rope. */
function Whip({ fx }: { fx: Fx }) {
  const w = fx.whip;
  if (!w) return null;
  const head = Math.min(1, w.t * 1.25), tail = Math.max(0, head - 0.4);
  const points = Array.from({ length: 15 }, (_, i) => {
    const s = tail + ((head - tail) * i) / 14;
    const p = whipPoint(w, s);
    const ripple = 9 * Math.sin(i * 0.9 - w.t * 22) * (1 - w.t);
    return { x: p.x + ripple * 0.5, y: p.y + ripple };
  });
  const d = points.map((p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join("");
  return <RopeStroke d={d} opacity={1 - Math.max(0, (w.t - 0.75) * 4)} />;
}

/** A knot sliding off a railing post, or cinching tight round it with a glint on the ring. */
function KnotFx({ fx, model, hand }: { fx: Fx; model: SceneModel; hand: Pt }) {
  const k = fx.knot;
  if (!k) return null;
  const post = model.posts.find((p) => p.view.index === k.post);
  const base = post ? { x: post.base.x, y: post.base.y - 24 } : { x: hand.x + 20, y: hand.y - 30 };
  const top = { x: base.x, y: base.y - 36 };
  let at: Pt, radius: number, opacity = 1;
  if (k.mode === "catch") {
    at = base;
    radius = 11 - 6.5 * Math.min(1, k.t / 0.45);
  } else if (k.t < 0.4) {
    const s = k.t / 0.4;
    at = { x: base.x, y: base.y + (top.y - base.y) * s };
    radius = 6;
  } else {
    const s = Math.min(1, (k.t - 0.4) / 0.6);
    const flip = { x: top.x + 14, y: top.y - 6 };
    const drop = s * s;
    at = s < 0.2
      ? { x: top.x + (flip.x - top.x) * (s / 0.2), y: top.y + (flip.y - top.y) * (s / 0.2) }
      : { x: flip.x + (hand.x - flip.x) * drop, y: flip.y + (hand.y - flip.y) * drop };
    radius = 6;
    opacity = 1 - Math.max(0, (s - 0.75) * 4);
  }
  const taut = k.mode === "catch" || k.t < 0.4;
  return (
    <g className="knotfx" opacity={opacity}>
      <RopeStroke d={ropePath(hand, at, { sag: taut ? 0 : 16 * Math.min(1, (k.t - 0.4) * 3) })} />
      <circle cx={at.x} cy={at.y} r={radius} className="knotBall" />
    </g>
  );
}

/** The halves of the snapped ladder rung falling away in a puff of dust. */
function RungBreak({ layout, t }: { layout: Layout; t: number }) {
  const ladder = layout.ladder;
  if (!ladder) return null;
  const cx = ladder.x + ladder.w / 2 + 2, cy = ladder.y + ladder.h * 0.38;
  const fall = t * t;
  return (
    <g className="rungfx" opacity={1 - t * 0.9}>
      <path d="M-11 0 H0" transform={`translate(${cx - 14 * t} ${cy + 80 * fall}) rotate(${-70 * t})`} />
      <path d="M0 0 H11" transform={`translate(${cx + 14 * t} ${cy + 100 * fall}) rotate(${80 * t})`} />
      {[-1, 0, 1].map((i) => <circle key={i} cx={cx + i * 12 * (0.4 + t)} cy={cy - 4 * t} r={3 + 8 * t} className="dust" opacity={0.5 * (1 - t)} />)}
    </g>
  );
}

/** Draws the chamber for one view and forwards clicks on objects as server actions. */
export function Scene({ view, transition, enabled, act }: SceneProps) {
  const layout = LAYOUTS[view.chamber];
  const model = useMemo(() => buildModel(view, layout), [view, layout]);
  const { pose, fx } = useScenePlayer(view, transition, model, layout);
  const wrap = useRef<HTMLDivElement>(null);
  const svg = useRef<SVGSVGElement>(null);
  const unit = useUnit(svg);
  const [hover, setHover] = useState<string | null>(null);
  const [focused, setFocused] = useState<string | null>(null);
  const [menu, setMenu] = useState<string | null>(null);
  const spots = useRef(new Map<string, SVGGElement>());

  const restartSpot: Hotspot = { id: "restart", targets: ["restart"], rect: { x: 8 * unit, y: 8 * unit, w: 40 * unit, h: 40 * unit }, kind: "object" };
  const live: Live[] = enabled
    ? [...model.hotspots, restartSpot]
      .map((spot) => ({ spot, choices: view.actions.filter((c) => spot.targets.includes(c.target)) }))
      .filter((h) => h.choices.length > 0)
    : [];
  const shown = live.find((h) => h.spot.id === (menu ?? hover ?? focused));
  const open = live.find((h) => h.spot.id === menu);

  useEffect(() => { if (!enabled) setMenu(null); }, [enabled]);
  useEffect(() => { setMenu(null); setHover(null); }, [view]);

  const closeMenu = () => {
    const id = menu;
    setMenu(null);
    if (id) requestAnimationFrame(() => spots.current.get(id)?.focus());
  };
  const choose = (h: Live) => {
    setHover(null);
    if (h.choices.length === 1) act(h.choices[0].action);
    else setMenu(h.spot.id);
  };
  const pick = (c: Choice) => { setMenu(null); act(c.action); };

  const tagAt = (e: EndId): Pt => ({ x: pose[key.x(key.end(e))] ?? 0, y: pose[key.y(key.end(e))] ?? 0 });
  const wheelPoint = (e: EndId) => {
    const w = pose[`${key.end(e)}.w`] ?? 0;
    const rim = w > 0 && "wheel" in pose ? rimPoint(layout, pose.wheel) : null;
    const base = tagAt(e);
    return rim ? { x: base.x + (rim.x - base.x) * w, y: base.y + (rim.y - base.y) * w } : base;
  };
  const knotWho = fx.knot?.who ?? "you";
  const knotHand = fx.knot?.end != null ? wheelPoint(fx.knot.end) : { x: pose[key.x(knotWho)] ?? 0, y: (pose[key.y(knotWho)] ?? 0) - 28 };
  const glintOn = fx.knot?.mode === "catch" ? fx.knot.post : null;
  const glint = fx.knot && fx.knot.t > 0.45 ? (fx.knot.t - 0.45) / 0.55 : 0;
  const tied = (t: string) => model.ends.some((e) => e.tie === t);

  return (
    <div ref={wrap} className={`scene${enabled ? "" : " off"}`}>
      <svg ref={svg} viewBox={`0 0 ${WIDTH} ${HEIGHT}`} role="group" aria-label={`Chamber ${view.chamber} of 3`}>
        <Defs />
        {layout.scenery}
        {layout.ring && <circle cx={layout.ring.x} cy={layout.ring.y} r={8} className="ringMark" />}
        {layout.nearRing && tied("nearRing") && <circle cx={layout.nearRing.x} cy={layout.nearRing.y} r={7} className="ringMark" />}
        <Wheel layout={layout} angle={pose.wheel ?? 0} creak={fx.creak} />
        <Bell layout={layout} sway={(pose.wheel ?? 0) * 0.12 + fx.bellSway} sound={fx.sound} rung={view.rung} />
        {view.plaque && layout.plaque && <Plaque rect={layout.plaque} />}
        <RailingInset layout={layout} posts={model.posts} glintOn={glintOn} glint={glint} />
        <Ropes layout={layout} model={model} pose={pose} fx={fx} />
        <Whip fx={fx} />
        {model.coilForms && "coil.x" in pose && <Coil x={pose["coil.x"]} y={pose["coil.y"]} opacity={fx.coilOpacity} />}
        {model.loads.map((l) => <LoadGlyph key={l.load} load={l.load} x={pose[key.x(key.load(l.load))]} y={pose[key.y(key.load(l.load))]} />)}
        {(Object.keys(layout.places) as PlaceKey[]).map((p) => {
          const spec = layout.places[p]!;
          const opacity = pose[key.fog(p)] ?? 0;
          return opacity > 0.01 && (
            <rect key={p} x={spec.x0 - 12} y={spec.y - 110} width={spec.x1 - spec.x0 + 24} height={135} rx={20}
              className="fog" fill="url(#fog)" filter="url(#soften)" opacity={opacity} />
          );
        })}
        {!model.coilForms && model.ends.map((e) => {
          const p = wheelPoint(e.end);
          return <Tag key={e.end} end={e.end} x={p.x} y={p.y} tied={e.tie !== null} />;
        })}
        {model.figures.map((f) => (
          <Figure key={f.who} who={f.who} x={pose[key.x(f.who)]} y={pose[key.y(f.who)]} hang={pose[`${f.who}.hang`] ?? 0}
            grips={f.grips.map(wheelPoint)} lean={fx.lean[f.who] ?? 0} />
        ))}
        <KnotFx fx={fx} model={model} hand={knotHand} />
        {fx.rung !== null && <RungBreak layout={layout} t={fx.rung} />}

        {live.map((h) => {
          const active = h.spot.id === (menu ?? hover ?? focused);
          const hit = atLeast(h.spot.rect, 44 * unit);
          const many = h.choices.length > 1;
          const r = h.spot.rect;
          return (
            <g
              key={h.spot.id} ref={(el) => { if (el) spots.current.set(h.spot.id, el); else spots.current.delete(h.spot.id); }}
              className={`hotspot ${h.spot.kind}${active ? " active" : ""}`} role="button" tabIndex={0}
              aria-label={describe(h.choices)} aria-haspopup={many ? "menu" : undefined} aria-expanded={many ? menu === h.spot.id : undefined}
              onPointerEnter={() => setHover(h.spot.id)} onPointerLeave={() => setHover(null)}
              onFocus={() => setFocused(h.spot.id)} onBlur={() => setFocused((f) => (f === h.spot.id ? null : f))}
              onClick={() => choose(h)}
              onKeyDown={(ev) => { if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); choose(h); } }}
            >
              <rect className="hit" x={hit.x} y={hit.y} width={hit.w} height={hit.h} />
              {h.spot.kind === "place"
                ? <>
                    <ellipse className="halo" cx={r.x + r.w / 2} cy={r.y + r.h - 8} rx={r.w / 2 - 6} ry={7} />
                    <g className="hint" transform={`translate(${r.x + r.w / 2 - 11 * unit} ${r.y + r.h - 40 * unit}) scale(${unit * 0.92})`}>
                      <ActionGlyph action={h.choices[0].action} target={h.choices[0].target} />
                    </g>
                  </>
                : h.spot.id === "restart"
                  ? <><circle className="halo" cx={r.x + r.w / 2} cy={r.y + r.h / 2} r={r.w / 2} />
                      <g className="hint" transform={`translate(${r.x + r.w / 2 - 12 * unit * 0.8} ${r.y + r.h / 2 - 12 * unit * 0.8}) scale(${unit * 0.8})`}>
                        <ActionGlyph action={h.choices[0].action} target="restart" />
                      </g></>
                  : <rect className="halo" x={r.x} y={r.y} width={r.w} height={r.h} rx={9} />}
            </g>
          );
        })}
        {open && <rect className="backdrop" width={WIDTH} height={HEIGHT} onClick={closeMenu} />}
        {open && (
          <RadialMenu
            at={{ x: open.spot.rect.x + open.spot.rect.w / 2, y: open.spot.rect.y + open.spot.rect.h / 2 }}
            choices={open.choices} unit={unit} onPick={pick} onClose={closeMenu}
          />
        )}
        {shown && !open && <Badge rect={shown.spot.rect} choices={shown.choices} unit={unit} />}
        {fx.flash > 0.01 && <rect width={WIDTH} height={HEIGHT} className="flash" opacity={fx.flash} />}
      </svg>
    </div>
  );
}
