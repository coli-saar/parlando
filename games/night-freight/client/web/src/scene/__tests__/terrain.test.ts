/**
 * Invariants of the drawn terrain against the track: no hill covers the rails.
 *
 * The terrain mesh samples `Geography.groundHeight` every 16 m and draws triangles between the samples, so on a hillside
 * a triangle can rise above a track that passes through it and bury the ballast and sleepers. These tests lay the real
 * track polylines on the real terrain grid and demand that the drawn surface stays below the ballast along both
 * edges and the middle of every track. Contract: they read only `terrainGrid`, `terrainHeightAt`, `trackPolylines`
 * and the geography.
 */
import { describe, expect, it } from "vitest";
import type { View } from "../../game";
import { Geography } from "../geography";
import { terrainGrid, terrainHeightAt } from "../landscape";
import { trackPolylines } from "../track";
import planning from "../../../../../server/examples/view-freight-planning.json";

const geo = new Geography((planning as unknown as View).map);
const grid = terrainGrid(geo);

describe("terrain and track", () => {
  it("never rises above the ballast along any track", () => {
    let worst = -Infinity, samples = 0;
    for (const line of trackPolylines(geo)) {
      for (let k = 0; k + 1 < line.length; k++) {
        const p = line[k], q = line[k + 1], len = Math.hypot(q.x - p.x, q.z - p.z);
        if (len < 1e-6) continue;
        const nx = -(q.z - p.z) / len, nz = (q.x - p.x) / len;
        for (let s = 0; s < len; s += 1) {
          const u = s / len, x = p.x + (q.x - p.x) * u, y = p.y + (q.y - p.y) * u, z = p.z + (q.z - p.z) * u;
          for (const off of [-3.5, -1.75, 0, 1.75, 3.5]) {
            worst = Math.max(worst, terrainHeightAt(grid, x + nx * off, z + nz * off) - (y - 0.4));
            samples++;
          }
        }
      }
    }
    expect(samples).toBeGreaterThan(10000);
    expect(worst).toBeLessThanOrEqual(0.01);
  });

  it("keeps the cuttings modest: few vertices are lowered and by little beyond the hillsides", () => {
    const raw = new Geography((planning as unknown as View).map);
    let lowered = 0, deepest = 0;
    for (let k = 0; k < grid.heights.length; k++) {
      const x = grid.positions[k * 3], z = grid.positions[k * 3 + 2];
      const d = raw.groundHeight(x, z) - grid.heights[k];
      if (d > 0.01) { lowered++; deepest = Math.max(deepest, d); }
    }
    expect(lowered / grid.heights.length).toBeLessThan(0.1);
    expect(deepest).toBeLessThan(40);
  });
});
