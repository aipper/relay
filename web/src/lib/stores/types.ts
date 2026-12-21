export type Health = { name: string; version: string };
export type LoginResponse = { access_token?: string; expires_at?: string };

export type AuthSessionResponse = {
  authenticated: boolean;
  username?: string;
  expires_at?: string;
};

export type PairStartResponse = {
  code: string;
  url: string;
  qr_svg: string;
  expires_at: string;
};

export type PairCompleteResponse = {
  username?: string;
  expires_at?: string;
};

export type PushConfigResponse = {
  enabled: boolean;
  public_key: string | null;
  subject?: string;
};

export type RunRow = {
  id: string;
  host_id: string;
  project_id?: string | null;
  tool: string;
  thread_id?: string | null;
  provider_session_id?: string | null;
  cwd: string;
  status: string;
  started_at: string;
  last_active_at?: string | null;
  pending_request_id?: string | null;
  pending_reason?: string | null;
  pending_prompt?: string | null;
  pending_op_tool?: string | null;
  pending_op_args_summary?: string | null;
  ended_at?: string | null;
  host_offline?: boolean;
  exit_code?: number | null;
  last_stderr?: string | null;
  has_tool_error?: boolean;
  session_todos?: SessionTodo[] | null;
};

export type ChatMessage = {
  key: string;
  api_id?: number;
  ts: string;
  role: "user" | "assistant" | "system";
  kind: string;
  actor?: string | null;
  request_id?: string | null;
  seq?: number | null;
  run_id?: string | null;
  text: string;
  data?: unknown;
};

export type ChatMessageApi = {
  id: number;
  seq?: number;
  ts: string;
  role: string;
  kind: string;
  actor?: string | null;
  request_id?: string | null;
  run_id?: string | null;
  text: string;
  data?: unknown;
};

export type ThreadSummary = {
  id: string;
  project_id?: string | null;
  host_id?: string | null;
  title: string;
  created_at: string;
  last_active_at?: string | null;
  active_run_id?: string | null;
  latest_run_id?: string | null;
  run_count?: number;
  current_run?: RunRow | null;
};

export type ThreadDetail = ThreadSummary & { runs: RunRow[] };

export type ProviderSessionCandidate = {
  provider: string;
  native_session_id: string;
  locator_kind: "provider_api" | "transcript_file" | string;
  locator: string;
  resumable: boolean;
  unavailable_reason?: string | null;
  title?: string | null;
  cwd?: string | null;
  updated_at?: string | null;
  project?: { root_path: string; name?: string | null; kind?: string | null; git_remote?: string | null; default_branch?: string | null } | null;
  bound?: boolean;
  unbound?: boolean;
  provider_session_id?: string | null;
  thread_id?: string | null;
  thread_title?: string | null;
  project_id?: string | null;
  archived?: boolean;
};



export type ThreadInputResponse = {
  thread_id: string;
  run_id: string;
  resumed: boolean;
  created_run: boolean;
  error?: string;
  message?: string;
};

export type ThreadClearResult = {
  thread_id: string;
  run_id: string;
  provider_session_id: string;
  previous_run_id?: string | null;
  previous_provider_session_id?: string | null;
};

export type ThreadForkResult = {
  thread_id: string;
  source_thread_id: string;
  run_id: string;
  provider_session_id: string;
  handoff_snapshot_id: string;
  handoff_snapshot_path: string;
};

export type HostInfo = {
  id: string;
  name?: string | null;
  last_seen_at?: string | null;
  online: boolean;
};

export type HostToolStatus = {
  tool: string;
  bin?: string | null;
  ok: boolean;
  error?: string | null;
  models?: string[] | null;
  default_model?: string | null;
  models_error?: string | null;
  models_note?: string | null;
};

export type WsEnvelope = {
  type: string;
  ts: string;
  host_id?: string;
  run_id?: string;
  seq?: number;
  data: unknown;
};

export type TodoItem = {
  id: string;
  text: string;
  done: boolean;
  created_at: string;
};

export type SessionTodo = {
  content: string;
  status: string;
  priority?: string;
};

export type SearchMatch = {
  path: string;
  line: number;
  column: number;
  text: string;
};

export type RiskKind = "read" | "write" | "exec" | "other";

export type PermissionActionBehavior = "approve" | "deny" | "abort" | "custom";

export type PermissionAction = {
  id: string;
  label: string;
  behavior?: PermissionActionBehavior | string;
};

export type PermissionSuggestion = {
  id?: string;
  label: string;
  text?: string;
};

export type AwaitingState = {
  reason?: string;
  prompt?: string;
  request_id?: string;
  op_tool?: string;
  op_args?: unknown;
  op_args_summary?: string;
  approve_text?: string;
  deny_text?: string;
  questions?: unknown;
  actions?: PermissionAction[];
  suggestions?: PermissionSuggestion[];
};

export type OutputMatch = {
  id: string;
  line: number;
  start: number;
  end: number;
};

export type HostGroup = {
  host_id: string;
  host: HostInfo | null;
  display_name: string;
  online: boolean;
  last_seen_at: string | null;
  sessions: RunRow[];
};

export type ProjectCounts = {
  total_runs: number;
  active_runs: number;
  awaiting_runs: number;
};

export type ProjectRow = {
  id: string;
  host_id: string;
  root_path: string;
  name: string;
  kind: "git" | "folder" | string;
  git_remote?: string | null;
  default_branch?: string | null;
  created_at: string;
  last_active_at?: string | null;
  archived_at?: string | null;
  counts?: ProjectCounts;
};

export type ProjectGroup = {
  project_id: string;
  project: ProjectRow | null;
  name: string;
  host_id: string;
  host: HostInfo | null;
  host_label: string;
  online: boolean;
  archived: boolean;
  sessions: RunRow[];
  counts: { running: number; pending: number };
  latest_at: string;
};

export type PairingRouteState = {
  code: string;
  status: "loading" | "success" | "error";
  error?: string;
};

export type DeepLinkTarget = {
  runId: string;
  focus?: string;
  req?: string;
  seq?: string;
};
