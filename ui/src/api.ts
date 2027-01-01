import type {
  Applied,
  McpReport,
  McpPreview,
  McpOptions,
  McpApplied,
  Catalogue,
  Detail,
  MachineInfo,
  MachineSetup,
  PlanView,
  Request,
  ScanResult,
  SetupApplied,
  SetupChoices,
  SetupLocal,
  SetupSaved,
  Summary,
  UpdateStatus,
  Updated,
} from "./types";

// The token arrives in the URL query, because a freshly opened tab has no other channel.
// It is moved into a header for every call after that, so it stops appearing in the
// address bar and in anything that logs a URL.
// Kept for this tab, because a reload starts again from an address that no longer has it.
const TOKEN = "toolbox-token";
const fresh = new URLSearchParams(window.location.search).get("t");
if (fresh) window.sessionStorage.setItem(TOKEN, fresh);
const token = fresh ?? window.sessionStorage.getItem(TOKEN) ?? "";

if (fresh) {
  const clean = new URL(window.location.href);
  clean.searchParams.delete("t");
  window.history.replaceState({}, "", clean.toString());
}

export function streamUrl(project?: number): string {
  const params = new URLSearchParams({ t: token });
  if (project !== undefined) params.set("project", String(project));
  return `/api/events?${params}`;
}

export class ApiError extends Error {
  constructor(
    message: string,
    readonly code: string,
    readonly status: number,
  ) {
    super(message);
  }
}

async function call<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(`/api${path}`, {
    ...init,
    headers: {
      "x-toolbox-token": token,
      ...(init?.body ? { "content-type": "application/json" } : {}),
      ...init?.headers,
    },
  });
  if (!response.ok) {
    // The server sends a structured error; fall back to the status only when it did not,
    // which means something failed before any handler ran.
    const body = await response.json().catch(() => null);
    throw new ApiError(
      body?.error ?? `${response.status} ${response.statusText}`,
      body?.code ?? "unknown",
      response.status,
    );
  }
  return (await response.json()) as T;
}

const post = <T,>(path: string, body: unknown): Promise<T> =>
  call<T>(path, { method: "POST", body: JSON.stringify(body) });

export const api = {
  mcpReport: (id: number) => call<McpReport>(`/projects/${id}/mcp`),
  mcpPreview: (id: number, options: McpOptions) => post<McpPreview>(`/projects/${id}/mcp/preview`, options),
  mcpApply: (id: string) => post<McpApplied>(`/mcp/apply/${id}`, {}),
  mcpRollback: (id: string) => post<McpApplied>(`/mcp/rollback/${id}`, {}),
  checkUpdate: () => call<UpdateStatus>("/update"),
  update: (tag: string) => post<Updated>("/update", { tag }),
  machine: () => call<MachineInfo>("/machine"),
  setup: () => call<MachineSetup>("/setup"),
  setupPlan: (choices: SetupChoices) => post<MachineSetup>("/setup/plan", choices),
  setupApply: (id: string, choices: SetupChoices) =>
    post<SetupApplied>("/setup/apply", { id, choices }),
  setupLocal: () => call<SetupLocal[]>("/setup/local"),
  setupSave: (ids: string[], profile: string) =>
    post<SetupSaved>("/setup/save", { ids, profile }),
  catalogue: () => call<Catalogue>("/catalogue"),
  projects: () => call<Summary[]>("/projects"),
  project: (id: number) => call<Detail>(`/projects/${id}`),

  scan: (roots: string[] = []) => post<ScanResult>("/projects/scan", { roots }),
  add: (path: string) => post<{ id: number }>("/projects/add", { path }),
  forget: (id: number) => post<boolean>(`/projects/${id}/forget`, {}),

  /** Always called before `apply`, so the board can show what it is about to do (D3). */
  plan: (id: number, request: Request) => post<PlanView>(`/projects/${id}/plan`, request),
  apply: (id: number, request: Request) => post<Applied>(`/projects/${id}/apply`, request),
};
