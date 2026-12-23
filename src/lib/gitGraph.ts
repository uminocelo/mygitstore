export const GRAPH_LANE_COLORS = [
  "#0a84ff", // blue
  "#30d158", // green
  "#ff9f0a", // orange
  "#bf5af2", // purple
  "#ff375f", // pink
  "#00c7be", // teal
  "#5e5ce6", // indigo
  "#ffd60a", // yellow
] as const;

export interface GraphCommitInput {
  sha: string;
  parents: string[];
  refs: string[];
}

export interface GraphLaneSegment {
  lane: number;
  color: string;
}

export interface GraphOutgoingEdge {
  toLane: number;
  color: string;
}

export interface GraphRowLayout {
  lane: number;
  color: string;
  isMerge: boolean;
  passThrough: GraphLaneSegment[];
  incoming: GraphLaneSegment[];
  outgoing: GraphOutgoingEdge[];
}

export interface GitGraphLegendItem {
  color: string;
  label: string;
}

export interface GitGraphLayout {
  rows: GraphRowLayout[];
  laneCount: number;
  legend: GitGraphLegendItem[];
}

interface ActiveLane {
  sha: string;
  color: string;
}

function pickBranchLabel(refs: string[]): string | null {
  for (const raw of refs) {
    if (raw.startsWith("HEAD -> ")) {
      return raw.slice("HEAD -> ".length).trim();
    }
  }
  for (const raw of refs) {
    if (!raw.startsWith("tag: ") && !raw.startsWith("origin/")) {
      return raw.trim();
    }
  }
  for (const raw of refs) {
    if (!raw.startsWith("tag: ") && raw !== "origin/HEAD") {
      return raw.trim();
    }
  }
  return null;
}

/**
 * Computes per-commit lane assignments, branch colors, pass-through rails,
 * incoming/outgoing edges, and a branch color legend.
 */
export function buildGitGraphLayout(
  commits: GraphCommitInput[],
): GitGraphLayout {
  const activeLanes: (ActiveLane | null)[] = [];
  let nextColorIdx = 0;
  let maxLane = 0;
  const colorOrder: string[] = [];
  const colorLabels = new Map<string, string>();

  const allocColor = (): string => {
    const color = GRAPH_LANE_COLORS[nextColorIdx % GRAPH_LANE_COLORS.length];
    nextColorIdx += 1;
    return color;
  };

  const findEmptyOrPush = (entry: ActiveLane): number => {
    const emptyIdx = activeLanes.indexOf(null);
    if (emptyIdx !== -1) {
      activeLanes[emptyIdx] = entry;
      return emptyIdx;
    }
    activeLanes.push(entry);
    return activeLanes.length - 1;
  };

  const rows: GraphRowLayout[] = commits.map((commit) => {
    const matchingLanes: number[] = [];
    for (let i = 0; i < activeLanes.length; i += 1) {
      if (activeLanes[i]?.sha === commit.sha) {
        matchingLanes.push(i);
      }
    }

    const passThrough: GraphLaneSegment[] = [];
    for (let i = 0; i < activeLanes.length; i += 1) {
      const slot = activeLanes[i];
      if (slot && !matchingLanes.includes(i)) {
        passThrough.push({ lane: i, color: slot.color });
      }
    }

    let nodeLane: number;
    let nodeColor: string;
    const incoming: GraphLaneSegment[] = [];

    if (matchingLanes.length === 0) {
      nodeColor = allocColor();
      nodeLane = findEmptyOrPush({ sha: commit.sha, color: nodeColor });
    } else {
      nodeLane = matchingLanes[0];
      nodeColor = activeLanes[nodeLane]!.color;
      for (const laneIdx of matchingLanes) {
        incoming.push({
          lane: laneIdx,
          color: activeLanes[laneIdx]!.color,
        });
        if (laneIdx !== nodeLane) {
          activeLanes[laneIdx] = null;
        }
      }
    }

    maxLane = Math.max(maxLane, nodeLane);

    const outgoing: GraphOutgoingEdge[] = [];
    if (commit.parents.length === 0) {
      activeLanes[nodeLane] = null;
    } else {
      const firstParent = commit.parents[0];
      const existingFirstIdx = activeLanes.findIndex(
        (slot, idx) => idx !== nodeLane && slot?.sha === firstParent,
      );

      if (existingFirstIdx !== -1) {
        activeLanes[nodeLane] = null;
        outgoing.push({ toLane: existingFirstIdx, color: nodeColor });
        maxLane = Math.max(maxLane, existingFirstIdx);
      } else {
        activeLanes[nodeLane] = { sha: firstParent, color: nodeColor };
        outgoing.push({ toLane: nodeLane, color: nodeColor });
      }

      for (let i = 1; i < commit.parents.length; i += 1) {
        const parentSha = commit.parents[i];
        const existingIdx = activeLanes.findIndex(
          (slot) => slot?.sha === parentSha,
        );
        if (existingIdx !== -1) {
          outgoing.push({
            toLane: existingIdx,
            color: activeLanes[existingIdx]!.color,
          });
          maxLane = Math.max(maxLane, existingIdx);
        } else {
          const branchColor = allocColor();
          const newLane = findEmptyOrPush({
            sha: parentSha,
            color: branchColor,
          });
          outgoing.push({ toLane: newLane, color: branchColor });
          maxLane = Math.max(maxLane, newLane);
        }
      }
    }

    if (!colorOrder.includes(nodeColor)) {
      colorOrder.push(nodeColor);
    }
    if (!colorLabels.has(nodeColor)) {
      const label = pickBranchLabel(commit.refs);
      if (label) {
        colorLabels.set(nodeColor, label);
      }
    }

    return {
      lane: nodeLane,
      color: nodeColor,
      isMerge: commit.parents.length > 1,
      passThrough,
      incoming,
      outgoing,
    };
  });

  const legend: GitGraphLegendItem[] = colorOrder.map((color, idx) => ({
    color,
    label: colorLabels.get(color) ?? `branch ${idx + 1}`,
  }));

  return {
    rows,
    laneCount: Math.max(1, maxLane + 1),
    legend,
  };
}
