/**
 * Regenerates `src/previewViews.json`, the fixtures behind the `?preview` browser.
 *
 * Input is `../scenarios.yaml`, which the server's tests write as JSON: per scenario an initial
 * pair of role views and, for each accepted step, the views after it and the notice each role is
 * sent. Output is a flat list of `{label, scenario, chamber, a, b, observation}` fixtures in
 * playing order, where `observation` holds each role's observation of the step (or null), so that
 * stepping through them animates exactly as live play would. After each scenario come "cue lab"
 * pairs: a setup fixture that repeats a real state, then the same state (or a hand-edited
 * successor) with one extra observation, so every cue can be watched in a chosen context even
 * where no scenario step produces it.
 *
 * Run with `npm run fixtures`; the output is deterministic.
 */
import { readFileSync, writeFileSync } from "node:fs";

const scenarios = JSON.parse(readFileSync(new URL("../../scenarios.yaml", import.meta.url), "utf8"));
const clone = (value) => JSON.parse(JSON.stringify(value));

/**
 * Cue labs, per scenario name. `base` is the 0-based step whose resulting views are repeated
 * (-1 for the initial views); `cue.actor` is the role ("A" or "B") that caused the cue, or null;
 * `to` optionally edits a view into its successor, and `reset` replaces both views by the initial ones.
 */
const labs = {
  "The hoist": [
    { base: 2, cue: { cue: "ranOff", actor: null, place: "floor", end: 1 }, to: (v) => { v.rope.overBeam = false; v.rope.up = null; } },
    { base: 9, cue: { cue: "inched", actor: "B", place: "floor", end: 0 } },
    { base: 7, cue: { cue: "heldFast", actor: "A", place: "floor", end: 0 } },
    { base: 4, cue: { cue: "tooHeavy", actor: "B", place: "floor", end: 1, to: "loft" } },
    { base: 3, cue: { cue: "tugged", actor: "B", place: "floor", end: 1, to: "loft" } },
    { base: -1, cue: { cue: "ladderSnapped", actor: "A", place: "floor" } },
    { base: 8, cue: { cue: "restarted", actor: "A" }, reset: true }
  ],
  "The traverse": [
    { base: 0, cue: { cue: "ropeShort", actor: "B", place: "hall", end: 0, to: "beamFoot" } },
    { base: 15, cue: { cue: "knotSlipped", actor: "B", place: "nearGallery", end: 1, post: 2 } },
    { base: 13, cue: { cue: "balked", actor: "B", place: "nearGallery" } }
  ],
  "The bell": []
};

/** The cue as `role` observes it. */
function perceived(spec, role) {
  return {
    cue: spec.cue,
    who: spec.actor ? (spec.actor === role ? "you" : "partner") : null,
    place: spec.place ?? null, end: spec.end ?? null, post: spec.post ?? null, to: spec.to ?? null, amount: spec.amount ?? 0
  };
}

const fixtures = [];
const push = (scenario, label, a, b, observation = { a: null, b: null }) =>
  fixtures.push({ label: `${scenario.name} · ${label}`, scenario: scenario.name, chamber: a.chamber, a, b, observation });

for (const scenario of scenarios) {
  const states = [{ label: "start", a: scenario.initial.a, b: scenario.initial.b }];
  scenario.steps.forEach((step, i) => {
    if (step.reject || !step.expect) return;
    const observed = (role) => step.notices?.[role]?.observation ?? null;
    states.push({
      label: `after ${i + 1}: ${step.actor} ${step.action.type}`,
      a: step.expect.a, b: step.expect.b, index: i, observation: { a: observed("a"), b: observed("b") }
    });
  });
  for (const s of states) push(scenario, s.label, s.a, s.b, s.observation);

  for (const lab of labs[scenario.name] ?? []) {
    const base = lab.base < 0 ? states[0] : states.find((s) => s.index === lab.base);
    if (!base) throw new Error(`${scenario.name}: no step ${lab.base}`);
    push(scenario, `lab ${lab.cue.cue} (setup)`, clone(base.a), clone(base.b));
    const next = lab.reset ? { a: clone(states[0].a), b: clone(states[0].b) } : { a: clone(base.a), b: clone(base.b) };
    if (lab.to) { lab.to(next.a); lab.to(next.b); }
    push(scenario, `lab ${lab.cue.cue}`, next.a, next.b, { a: perceived(lab.cue, "A"), b: perceived(lab.cue, "B") });
  }
}

writeFileSync(new URL("../src/previewViews.json", import.meta.url), JSON.stringify(fixtures) + "\n");
console.log(`wrote ${fixtures.length} fixtures`);
