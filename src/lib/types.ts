export interface EventRow {
  id: number;
  ts: number;
  kind: string;
  app: string | null;
  title: string | null;
  duration_ms: number | null;
  mode: string | null;
  ocr_text: string | null;
  vision_desc?: string;
  /** Stable session membership; null = not yet organized. */
  session_id: number | null;
  /** Per-event description from the summarize LLM pass. */
  llm_desc: string | null;
}

/** A distraction parked from a nudge card: what was on screen then. */
export interface VaultItem {
  id: number;
  ts: number;
  decision_id: number | null;
  app: string;
  title: string | null;
  url: string | null;
}

export interface SessionGroup {
  /** Stable session ID — corrections and renames reference this. */
  id: number;
  title: string;
  distraction: boolean;
  /** User-touched; organize passes never modify pinned sessions. */
  pinned: boolean;
  /** Still absorbing new events — the live head of the timeline. */
  open: boolean;
  events: EventRow[];
  total_duration_ms: number;
}

export interface SummariesResponse {
  generated_at: number;
  groups: SessionGroup[];
}

export interface FocusWindow {
  hour_start: number;
  hour_end: number;
  total_focus_ms: number;
  label: string;
}

export interface AppCluster {
  apps: string[];
  session_count: number;
}

export interface DriftOrigin {
  app: string;
  from_app: string;
  count: number;
}

export interface HeatmapData {
  cells: number[];
  max_value: number;
  day_labels: string[];
  hour_labels: string[];
}

export interface RhythmReport {
  focus_windows: FocusWindow[];
  fingerprint: AppCluster[];
  drift_origins: DriftOrigin[];
  heatmap: HeatmapData;
}
