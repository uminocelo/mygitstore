import { describe, expect, it } from "vitest";
import { buildGitGraphLayout, GRAPH_LANE_COLORS } from "./gitGraph";

describe("buildGitGraphLayout", () => {
  it("keeps a linear history on lane 0 with a single color", () => {
    const layout = buildGitGraphLayout([
      { sha: "c3", parents: ["c2"], refs: ["HEAD -> main"] },
      { sha: "c2", parents: ["c1"], refs: [] },
      { sha: "c1", parents: [], refs: [] },
    ]);

    expect(layout.laneCount).toBe(1);
    expect(layout.rows.map((r) => r.lane)).toEqual([0, 0, 0]);
    expect(layout.rows[0].color).toBe(GRAPH_LANE_COLORS[0]);
    expect(layout.rows[0].incoming).toEqual([]);
    expect(layout.rows[0].outgoing).toEqual([
      { toLane: 0, color: GRAPH_LANE_COLORS[0] },
    ]);
    expect(layout.rows[1].incoming).toEqual([
      { lane: 0, color: GRAPH_LANE_COLORS[0] },
    ]);
    expect(layout.rows[2].outgoing).toEqual([]);
  });

  it("allocates a distinct lane and color for a merged branch and connects both parents", () => {
    const layout = buildGitGraphLayout([
      { sha: "m1", parents: ["c2", "f1"], refs: ["HEAD -> main"] },
      { sha: "f1", parents: ["c1"], refs: ["feat"] },
      { sha: "c2", parents: ["c1"], refs: [] },
      { sha: "c1", parents: [], refs: [] },
    ]);

    expect(layout.laneCount).toBe(2);
    // Merge commit on lane 0 connects down to lane 0 (c2) and lane 1 (f1)
    expect(layout.rows[0].isMerge).toBe(true);
    expect(layout.rows[0].lane).toBe(0);
    expect(layout.rows[0].outgoing).toEqual([
      { toLane: 0, color: GRAPH_LANE_COLORS[0] },
      { toLane: 1, color: GRAPH_LANE_COLORS[1] },
    ]);

    // f1 on lane 1 has lane 0 passing through, and curves its first parent c1 or keeps lane 1 until c1
    expect(layout.rows[1].lane).toBe(1);
    expect(layout.rows[1].color).toBe(GRAPH_LANE_COLORS[1]);
    expect(layout.rows[1].passThrough).toEqual([
      { lane: 0, color: GRAPH_LANE_COLORS[0] },
    ]);

    // c2 on lane 0 has lane 1 passing through, and curves its first parent c1 into lane 1
    expect(layout.rows[2].lane).toBe(0);
    expect(layout.rows[2].passThrough).toEqual([
      { lane: 1, color: GRAPH_LANE_COLORS[1] },
    ]);
    expect(layout.rows[2].outgoing).toEqual([
      { toLane: 1, color: GRAPH_LANE_COLORS[0] },
    ]);

    // c1 sits on lane 1 receiving the continuing branch from lane 1
    expect(layout.rows[3].lane).toBe(1);
    expect(layout.rows[3].incoming).toEqual([
      { lane: 1, color: GRAPH_LANE_COLORS[1] },
    ]);
    expect(layout.rows[3].outgoing).toEqual([]);
    expect(layout.legend).toEqual([
      { color: GRAPH_LANE_COLORS[0], label: "main" },
      { color: GRAPH_LANE_COLORS[1], label: "feat" },
    ]);
  });
});
