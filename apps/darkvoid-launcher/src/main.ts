import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { open } from '@tauri-apps/plugin-dialog'
import { applyTheme, DEFAULT_THEME_ID, THEME_PRESETS } from './themes'
import { LOCALE_OPTIONS, setLocale, t } from './i18n'

type TabId =
  | 'library'
  | 'warmup'
  | 'mods'
  | 'graphics'
  | 'autoscaler'
  | 'saves'
  | 'benchmark'
  | 'system'
  | 'logs'

interface CoreQualityConfig {
  console_profile: string
  quality_preset: string
  upscaling_method: string
  upscaling_mode: string
  sharpness: number
  frame_gen_type: string
  frame_gen_unlock: boolean
  nvidia_reflex: string
  reflex_frame_warp: boolean
  texture_quality: string
  draw_distance_scale: number
  crowd_traffic_density: number
  skip_intro: boolean
}

interface NeuralRenderingConfig {
  enabled: boolean
  preset: string
  strength: number
  temporal_stability: number
  lighting_reconstruction: number
  skin_detail: number
  foliage_detail: number
  reflection_boost: number
  sharpen: number
  color_fidelity: number
}

interface GraphicsConfig {
  schema_version: number
  core: CoreQualityConfig
  neural_rendering: NeuralRenderingConfig
  frame_pacing: {
    smooth_enabled: boolean
    waitable_timer: boolean
    cap_mode: string
    frame_rate_cap: number
  }
  gpu: {
    indirect_guard: boolean
    vram_spill_allowed: boolean
    driver_cache_warm: string
    dstorage_store_zlib: boolean
    queue_coalesce: boolean
  }
  shaders: {
    cut_toggles: string[]
    reject_stale_pack: boolean
  }
  diagnostics: {
    hitch_threshold_ms: number
    hitch_detail: boolean
  }
  autoscaler: {
    enabled: boolean
    target_fps: number
    min_render_scale_pct: number
    max_render_scale_pct: number
    hysteresis_frames: number
    cooldown_frames: number
  }
}

interface LibraryEntry {
  id: string
  title: string
  publisher: string
  title_id: string
  version: string
  exe_path: string
  playtime_minutes: number
  last_played: string
  last_played_epoch: number
  build_id: string
  notes: string
  missing_dlls: string[]
}

interface ArtworkPayload {
  title_id: string
  hero_data_url: string | null
  poster_data_url: string | null
}

interface DiscoveredGame {
  root_dir: string
  exe_path: string
  title: string
  publisher: string
  title_id: string
  version: string
  missing_dlls: string[]
  found_dlls: string[]
  hero_cached_path: string
  poster_cached_path: string
}

interface LibraryState {
  selected_id: string
  sort_by: string
  entries: LibraryEntry[]
}

interface WarmupState {
  status: 'warmed' | 'needs_warmup' | 'running' | 'error'
  mode: string
  include_shaders: boolean
  include_pipelines: boolean
  include_world_prep: boolean
  shaders_ready: boolean
  pipelines_ready: boolean
  world_prep_ready: boolean
  world_prep_status: string
  world_prep_percent: number
  build_digest: string
  gpu_driver: string
  translated: number
  cached: number
  pipelines_built: number
  missing_shaders: number
  elapsed_secs: number
  stage: string
  error_detail: string
  last_updated: string
}

interface HardwareInfo {
  gpu_name: string
  vram_total_gb: number
  ram_total_gb: number
  rebar_status: string
  driver_version: string
  is_nvidia: boolean
  is_amd: boolean
}

interface WorkspaceInfo {
  base_dir: string
  root_dir: string
  data_dir: string
  saves_dir: string
  shaders_dir: string
  pipelines_dir: string
  zlib_cache_dir: string
  config_path: string
  engine_present: boolean
  watch_present: boolean
  cli_present: boolean
  nvprofile_present: boolean
  shader_count: number
  cut_toggles_available: string[]
  detected_build: string
  build_digest: string
  launcher_version: string
  default_game_exe: string
  default_game_exists: boolean
}

interface LauncherPaths {
  data_dir: string
  saves_dir: string
  shaders_dir: string
  pipelines_dir: string
  zlib_cache_dir: string
  artwork_dir: string
  mods_dir: string
  logs_dir: string
  runtime_dir: string
  shader_manifest_path: string
  fallback_sdk_dirs: string[]
}

interface SaveEntry {
  name: string
  size_bytes: number
  modified: string
}

interface ExternalSaveCandidate {
  source_name: string
  source_path: string
  file_count: number
  total_size_bytes: number
  last_modified: string
  last_modified_epoch: number
  title_id: string
}

interface ImportSaveResult {
  backup_path: string | null
  copied_files: number
  total_size_bytes: number
  destination: string
}

interface DependencyRow {
  id: string
  name: string
  group: string
  relative_path: string
  expected_version: string
  expected_sha256: string
  actual_sha256: string | null
  status: 'ok' | 'missing' | 'mismatch'
  optional: boolean
  local_fallback_available: boolean
}

interface PrereqRow {
  name: string
  status: string
  detail: string
}

interface DependencyReport {
  ok: number
  missing: number
  mismatch: number
  total: number
  rows: DependencyRow[]
  prereqs: PrereqRow[]
}

interface DepProgressEvent {
  id: string
  relative_path: string
  stage: string
  message: string
  done: number
  total: number
}

interface UpdateInfo {
  current_version: string
  latest_version: string | null
  update_available: boolean
  release_url: string | null
  message: string
}

interface UpdateProgressEvent {
  stage: 'downloading' | 'verifying' | 'applying' | 'restarting' | 'error'
  percent: number
  message: string
}

const DEFAULT_CORE: CoreQualityConfig = {
  console_profile: 'series_s',
  quality_preset: 'balanced',
  upscaling_method: 'dlss',
  upscaling_mode: 'quality',
  sharpness: 35,
  frame_gen_type: 'off',
  frame_gen_unlock: false,
  nvidia_reflex: 'on',
  reflex_frame_warp: false,
  texture_quality: 'high',
  draw_distance_scale: 100,
  crowd_traffic_density: 100,
  skip_intro: true,
}

const state = {
  tab: 'library' as TabId,
  search: '',
  themeId: localStorage.getItem('darkvoid.theme') || DEFAULT_THEME_ID,
  locale: localStorage.getItem('darkvoid.locale') || 'en',
  ws: null as WorkspaceInfo | null,
  paths: null as LauncherPaths | null,
  hw: null as HardwareInfo | null,
  cfg: null as GraphicsConfig | null,
  cfgUndo: null as GraphicsConfig | null,
  lib: null as LibraryState | null,
  warmup: null as WarmupState | null,
  saves: [] as SaveEntry[],
  showImportModal: false,
  importScanning: false,
  externalSaves: [] as ExternalSaveCandidate[],
  selectedSavePath: '',
  depReport: null as DependencyReport | null,
  depProgress: null as DepProgressEvent | null,
  depBusy: false,
  updateInfo: null as UpdateInfo | null,
  updateProgress: null as UpdateProgressEvent | null,
  checkingUpdate: false,
  installingUpdate: false,
  artwork: {} as Record<string, ArtworkPayload>,
  modsText: 'Click Refresh to scan loaded mods and hooks.',
  modsCount: 0,
  nvText: '',
  dxcacheText: '',
  verifyText: '',
  benchText: '',
  logsText: '',
  toast: '',
  showDetails: false,
  showExperimental: false,
  showAdvancedGpu: false,
}

let toastTimer: number | undefined
function notify(msg: string) {
  state.toast = msg
  render()
  if (toastTimer) window.clearTimeout(toastTimer)
  toastTimer = window.setTimeout(() => {
    state.toast = ''
    render()
  }, 3200)
}

function esc(value: string | number | undefined | null): string {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

function formatPlaytime(mins: number): string {
  if (mins <= 0) return 'Not played yet'
  const h = Math.floor(mins / 60)
  const m = mins % 60
  return h > 0 ? `${h}h ${m}m played` : `${m}m played`
}

function estimateVramGb(cfg: GraphicsConfig): number {
  let gb = 3.6
  if (cfg.core.console_profile === 'series_x') gb += 1.4
  if (cfg.core.texture_quality === 'ultra') gb += 2.2
  else if (cfg.core.texture_quality === 'high') gb += 1.2
  else if (cfg.core.texture_quality === 'medium') gb += 0.5
  if (cfg.core.frame_gen_type !== 'off') gb += 0.8
  if (cfg.core.upscaling_mode === 'native') gb += 1.1
  else if (cfg.core.upscaling_mode === 'quality') gb += 0.4
  gb += ((cfg.core.draw_distance_scale - 100) / 100) * 0.9
  gb += ((cfg.core.crowd_traffic_density - 100) / 100) * 0.5
  if (cfg.neural_rendering.enabled) gb += 1.2
  return Math.max(2.5, Math.round(gb * 10) / 10)
}

function isWarmupFullyReady(): boolean {
  return state.warmup?.status === 'warmed'
}

function warmupDotClass(): string {
  const s = state.warmup?.status
  if (s === 'warmed') return 'ok'
  if (s === 'running') return 'cyan'
  return 'warn'
}

function activeProfileSummary(): string {
  if (!hasSelectedGame()) return 'No game selected · Select a game folder to begin'
  if (!state.cfg) return 'Balanced · Series S · DLSS Quality'
  const preset = state.cfg.core.quality_preset
  const consoleLabel = state.cfg.core.console_profile === 'series_x' ? 'Series X' : 'Series S'
  const up = state.cfg.core.upscaling_method.toUpperCase()
  const mode = state.cfg.core.upscaling_mode
  return `${cap(preset)} · ${consoleLabel} · ${up} ${cap(mode)}`
}

function cap(s: string): string {
  return s ? s[0].toUpperCase() + s.slice(1) : s
}

function hasSelectedGame(): boolean {
  const lib = state.lib
  if (!lib || !lib.selected_id || lib.entries.length === 0) return false
  return lib.entries.some((e) => e.id === lib.selected_id)
}

function selectedGame(): LibraryEntry | null {
  const lib = state.lib
  if (!lib || !lib.selected_id || lib.entries.length === 0) return null
  return lib.entries.find((e) => e.id === lib.selected_id) ?? null
}

function renderNoGameGate(feature: string): string {
  return `
    <div class="card" style="padding:36px 28px;text-align:center;max-width:560px;margin:48px auto;">
      <img src="/darkvoid-icon.png" alt="DarkVoid" style="width:52px;height:52px;border-radius:12px;margin-bottom:14px;opacity:0.9;" />
      <div class="page-title" style="margin-bottom:8px;">No Game Selected</div>
      <div class="card-desc" style="margin-bottom:20px;">
        Select or drop your game folder (e.g. <strong>D:\\Grand Theft Auto VI\\Game</strong>) to unlock <strong>${esc(feature)}</strong> and all launch options.
      </div>
      <button class="btn btn-primary" data-action="add-game">+ Select Game Folder</button>
    </div>
  `
}

async function loadArtworkForLibrary() {
  const entries = state.lib?.entries ?? []
  for (const e of entries) {
    const tid = e.title_id || e.build_id
    if (!tid || state.artwork[tid]) continue
    try {
      const payload = await invoke<ArtworkPayload>('get_artwork_data', { titleId: tid })
      state.artwork[tid] = payload
    } catch {
      // keep fallback
    }
  }
}

async function importGameFolder(folderPath: string) {
  const [updatedLib, info] = await invoke<[LibraryState, DiscoveredGame]>('add_game_folder', {
    folderPath,
  })
  state.lib = updatedLib
  if (info.title_id) {
    delete state.artwork[info.title_id]
  }
  await loadArtworkForLibrary()
  const dllNote =
    info.missing_dlls.length > 0
      ? ` (missing DLLs: ${info.missing_dlls.join(', ')})`
      : ' · 4/4 companion DLLs OK'
  notify(`Added ${info.title} [${info.title_id}]${dllNote}`)
}

function modifiedDot(changed: boolean): string {
  return changed ? '<span class="dot cyan" title="Modified from default"></span>' : ''
}

const ICONS: Record<TabId, string> = {
  library: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/></svg>',
  warmup: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2c1 4 5 6 5 10a5 5 0 1 1-10 0c0-2 1-4 2-5 0 2 1 3 2 3-1-2 0-5 1-8z"/></svg>',
  mods: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/></svg>',
  graphics: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4"/></svg>',
  autoscaler: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 20V10M18 20V4M6 20v-4"/></svg>',
  saves: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><path d="M17 21v-8H7v8M7 3v5h8"/></svg>',
  benchmark: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M13 2L3 14h9l-1 8 10-12h-9l1-8z"/></svg>',
  system: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.2.6.8 1 1.5 1H21a2 2 0 1 1 0 4h-.09c-.7 0-1.3.4-1.51 1z"/></svg>',
  logs: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><path d="M14 2v6h6M8 13h8M8 17h8M8 9h2"/></svg>',
}

function renderLibrary(): string {
  const g = selectedGame()
  const ready = isWarmupFullyReady()
  const lib = state.lib ?? { selected_id: '', sort_by: 'recent', entries: [] }
  let filtered = lib.entries.filter(
    (e) =>
      !state.search.trim() ||
      e.title.toLowerCase().includes(state.search.trim().toLowerCase()) ||
      e.exe_path.toLowerCase().includes(state.search.trim().toLowerCase()),
  )
  filtered = [...filtered].sort((a, b) => {
    if (lib.sort_by === 'name') return a.title.localeCompare(b.title)
    if (lib.sort_by === 'playtime') return b.playtime_minutes - a.playtime_minutes
    return b.last_played_epoch - a.last_played_epoch
  })
  const consoleLabel = state.cfg?.core.console_profile === 'series_x' ? 'Series X' : 'Series S'
  const heroArt = g ? state.artwork[g.title_id || g.build_id]?.hero_data_url : null
  const heroStyle = heroArt
    ? `style="background-image: linear-gradient(90deg, #0b0d12 0%, rgba(11, 13, 18, 0.88) 38%, rgba(11, 13, 18, 0.18) 100%), url('${heroArt}')"`
    : ''

  return `
    ${
      g
        ? `
    <div class="hero-card">
      <div class="hero-art ${heroArt ? '' : 'hero-art-fallback'}" ${heroStyle}></div>
      <div class="hero-content">
        <div class="hero-eyebrow">${esc(t('JUMP BACK IN'))}</div>
        <div class="hero-title">${esc(g.title)}</div>
        <div class="hero-meta">
          <span>${esc(formatPlaytime(g.playtime_minutes))}</span>
          <span>•</span>
          <span>Last played: ${esc(g.last_played)}</span>
          <span class="pill ${ready ? 'ok' : 'cyan'}">
            <span class="dot ${ready ? 'ok' : 'cyan'}"></span>
            ${ready ? 'Shaders ready' : 'Warm-up recommended'}
          </span>
        </div>
        <div class="hero-actions">
          <button class="btn btn-primary" data-action="play">PLAY · ${esc(consoleLabel)}</button>
          <button class="btn" data-action="toggle-details">${state.showDetails ? 'Hide Details' : 'Details'}</button>
        </div>
      </div>
    </div>`
        : `
    <div class="hero-card">
      <div class="hero-art hero-art-fallback"></div>
      <div class="hero-content">
        <div class="hero-eyebrow">GET STARTED</div>
        <div class="hero-title">Select Your Game Folder</div>
        <div class="hero-meta">
          <span>No game is selected yet. Pick or drop your game folder to activate Graphics, Warm-up, Saves, Mods, and Play.</span>
        </div>
        <div class="hero-actions">
          <button class="btn btn-primary" data-action="add-game">+ Select Game Folder</button>
        </div>
      </div>
    </div>`
    }

    ${
      g && state.showDetails
        ? `<div class="card">
            <div class="card-title">Game Details <span class="pill">${esc(g.title_id || g.build_id)}${g.version ? ` · v${esc(g.version)}` : ''}</span></div>
            <div class="setting-row">
              <div class="setting-label-wrap">
                <div class="setting-label">Executable Path</div>
                <div class="setting-hint">${esc(g.exe_path)}</div>
              </div>
              <button class="btn btn-sm" data-action="browse-game">Change Folder…</button>
            </div>
            <div class="setting-row">
              <div class="setting-label-wrap">
                <div class="setting-label">Companion Title DLLs</div>
                <div class="setting-hint">${
                  g.missing_dlls && g.missing_dlls.length > 0
                    ? `Missing: ${esc(g.missing_dlls.join(', '))}`
                    : 'All 4 required DLLs detected'
                }</div>
              </div>
              <span class="pill ${g.missing_dlls && g.missing_dlls.length > 0 ? 'warn' : 'ok'}">${
                g.missing_dlls && g.missing_dlls.length > 0 ? 'Incomplete' : 'Ready'
              }</span>
            </div>
            <div class="setting-row">
              <div class="setting-label-wrap">
                <div class="setting-label">Portable Data Root</div>
                <div class="setting-hint">${esc(state.ws?.data_dir || 'data')}</div>
              </div>
              <button class="btn btn-sm" data-action="open-folder" data-target="data">Open Folder</button>
            </div>
          </div>`
        : ''
    }

    <div class="section-bar">
      <div class="section-bar-left">
        <div class="section-heading">All games</div>
        <span class="nav-badge">${filtered.length}</span>
      </div>
      <select class="select" id="sort-games">
        <option value="recent" ${lib.sort_by === 'recent' ? 'selected' : ''}>Recently played</option>
        <option value="name" ${lib.sort_by === 'name' ? 'selected' : ''}>Name</option>
        <option value="playtime" ${lib.sort_by === 'playtime' ? 'selected' : ''}>Playtime</option>
      </select>
    </div>

    <div class="games-grid">
      ${filtered
        .map((entry) => {
          const poster = state.artwork[entry.title_id || entry.build_id]?.poster_data_url
          const thumbStyle = poster
            ? `style="background-image: linear-gradient(180deg, transparent 50%, var(--surface) 100%), url('${poster}')"`
            : ''
          return `
        <button class="game-card ${g && entry.id === g.id ? 'selected' : ''}" data-select-game="${esc(entry.id)}">
          <div class="game-thumb ${poster ? '' : 'game-thumb-fallback'}" ${thumbStyle}></div>
          <div class="game-card-body">
            <div class="game-card-title">${esc(entry.title)}</div>
            <div class="game-card-meta">${esc(formatPlaytime(entry.playtime_minutes))} · ${esc(entry.last_played)}</div>
          </div>
        </button>`
        })
        .join('')}
      <button class="dropzone-card" data-action="add-game">
        <strong style="font-size:15px;">+ Add games</strong>
        <span style="font-size:11.5px;">Click or drop a game folder here</span>
      </button>
    </div>
  `
}

function renderWarmup(): string {
  const w = state.warmup
  const status = w?.status || 'needs_warmup'
  const pillClass = status === 'warmed' ? 'ok' : status === 'running' ? 'cyan' : 'warn'
  const pillText =
    status === 'warmed'
      ? 'Ready'
      : status === 'running'
        ? 'Warming up…'
        : status === 'error'
          ? 'Error'
          : 'Needs Warm-up'
  return `
    <div class="page-header">
      <div>
        <div class="page-title">Warm-up</div>
        <div class="page-sub">Sync &amp; validate real DXIL shaders and pipeline cache inside your configured DarkVoid data folder.</div>
      </div>
      <span class="pill ${pillClass}">
        <span class="dot ${warmupDotClass()}"></span>
        ${pillText}
      </span>
    </div>

    <div class="grid-2">
      <div class="card">
        <div class="card-title">Targets & Mode <button class="btn btn-sm btn-ghost" data-action="goto-paths">Change Paths</button></div>
        <div class="setting-row">
          <div class="setting-label-wrap">
            <div class="setting-label">Shaders (DXIL / shader-replace / cut)</div>
            <div class="setting-hint">${esc(state.paths?.shaders_dir || state.ws?.shaders_dir || '')}</div>
          </div>
          <input type="checkbox" class="toggle" id="wu-shaders" ${w?.include_shaders !== false ? 'checked' : ''} />
        </div>
        <div class="setting-row">
          <div class="setting-label-wrap">
            <div class="setting-label">Pipelines (D3D12 PSO Cache)</div>
            <div class="setting-hint">${esc(state.paths?.pipelines_dir || state.ws?.pipelines_dir || '')}</div>
          </div>
          <input type="checkbox" class="toggle" id="wu-pipelines" ${w?.include_pipelines !== false ? 'checked' : ''} />
        </div>
        <div class="setting-row">
          <div class="setting-label-wrap">
            <div class="setting-label">World Preparation (Stage 2 · Kelvaroq)</div>
            <div class="setting-hint">Pre-indexes pipeline library &amp; world-batch state (${w?.mode === 'complete' ? 'world stop · 20s quiet' : 'menu stop · 10s quiet'})</div>
          </div>
          <input type="checkbox" class="toggle" id="wu-world" ${w?.include_world_prep !== false ? 'checked' : ''} />
        </div>
        <div class="setting-row">
          <div class="setting-label-wrap">
            <div class="setting-label">Warm-up Mode</div>
            <div class="setting-hint">Essential (core DXIL) or Complete (includes cut toggles)</div>
          </div>
          <select class="select" id="wu-mode">
            <option value="essential" ${w?.mode !== 'complete' ? 'selected' : ''}>Essential</option>
            <option value="complete" ${w?.mode === 'complete' ? 'selected' : ''}>Complete</option>
          </select>
        </div>
        <div style="display:flex;gap:8px;margin-top:12px;">
          <button class="btn btn-primary" data-action="warmup-run" ${status === 'running' ? 'disabled' : ''}>Warm Up Now</button>
          <button class="btn" data-action="warmup-verify" ${status === 'running' ? 'disabled' : ''}>Verify</button>
          <button class="btn btn-ghost" data-action="warmup-rebuild" ${status === 'running' ? 'disabled' : ''}>Rebuild</button>
        </div>
      </div>

      <div class="card">
        <div class="card-title">Current Stage</div>
        <div class="card-desc">${esc(w?.stage || 'Needs Warm-up')}</div>
        ${w?.error_detail ? `<div style="color:var(--danger);font-size:12px;margin-bottom:10px;">${esc(w.error_detail)}</div>` : ''}
        <div class="grid-2" style="gap:10px;">
          <div class="metric-box">
            <div class="metric-label">Translated</div>
            <div class="metric-value">${esc(w?.translated ?? 0)}</div>
          </div>
          <div class="metric-box">
            <div class="metric-label">Cached</div>
            <div class="metric-value">${esc(w?.cached ?? 0)}</div>
          </div>
          <div class="metric-box">
            <div class="metric-label">Pipelines Built</div>
            <div class="metric-value">${esc(w?.pipelines_built ?? 0)}</div>
          </div>
          <div class="metric-box">
            <div class="metric-label">Elapsed Time</div>
            <div class="metric-value">${esc(w?.elapsed_secs ?? 0)}s</div>
          </div>
        </div>
        <div class="metric-box" style="margin-top:10px;">
          <div class="metric-label">World Prep (Stage 2)</div>
          <div style="font-size:13px;font-weight:600;margin-top:3px;">${esc(w?.world_prep_status || 'Idle')}</div>
        </div>
        <div style="margin-top:10px;font-size:11.5px;color:var(--fg-subtle);">
          Build Digest: <strong>${esc(state.ws?.build_digest || '7952987A')}</strong> · Driver: <strong>${esc(state.hw?.driver_version || 'unknown')}</strong>
        </div>
      </div>
    </div>
  `
}

function renderGraphics(): string {
  const cfg = state.cfg
  if (!cfg) return '<div class="card">Loading configuration…</div>'
  const c = cfg.core
  const nr = cfg.neural_rendering
  const est = estimateVramGb(cfg)
  const totalVram = state.hw?.vram_total_gb || 12
  const pct = Math.min(100, Math.round((est / Math.max(1, totalVram)) * 100))

  return `
    <div class="page-header">
      <div>
        <div class="page-title">Graphics</div>
        <div class="page-sub">12 core runtime & upscaling controls · Saved to graphics.json with .bak auto-backup.</div>
      </div>
      <div style="display:flex;gap:8px;">
        <button class="btn btn-primary" data-action="auto-optimize">Auto-Detect & Optimize for This PC</button>
        ${state.cfgUndo ? '<button class="btn btn-ghost" data-action="undo-optimize">Undo</button>' : ''}
        <button class="btn" data-action="save-cfg">Save</button>
      </div>
    </div>

    <div class="graphics-layout">
      <div>
        <div class="card">
          <div class="card-title">Core Quality & Upscaling</div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Console Quality Profile ${modifiedDot(c.console_profile !== DEFAULT_CORE.console_profile)}</div>
              <div class="setting-hint">Base render target profile</div>
            </div>
            <select class="select" data-core="console_profile">
              <option value="series_s" ${c.console_profile === 'series_s' ? 'selected' : ''}>Series S</option>
              <option value="series_x" ${c.console_profile === 'series_x' ? 'selected' : ''}>Series X</option>
            </select>
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Quality Preset ${modifiedDot(c.quality_preset !== DEFAULT_CORE.quality_preset)}</div>
            </div>
            <select class="select" data-core="quality_preset">
              <option value="performance" ${c.quality_preset === 'performance' ? 'selected' : ''}>Performance</option>
              <option value="balanced" ${c.quality_preset === 'balanced' ? 'selected' : ''}>Balanced</option>
              <option value="quality" ${c.quality_preset === 'quality' ? 'selected' : ''}>Quality</option>
              <option value="ultra" ${c.quality_preset === 'ultra' ? 'selected' : ''}>Ultra</option>
            </select>
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Upscaling Method ${modifiedDot(c.upscaling_method !== DEFAULT_CORE.upscaling_method)}</div>
            </div>
            <select class="select" data-core="upscaling_method">
              <option value="dlss" ${c.upscaling_method === 'dlss' ? 'selected' : ''}>DLSS</option>
              <option value="fsr" ${c.upscaling_method === 'fsr' ? 'selected' : ''}>FSR 4</option>
              <option value="xess" ${c.upscaling_method === 'xess' ? 'selected' : ''}>XeSS 3</option>
              <option value="taau" ${c.upscaling_method === 'taau' ? 'selected' : ''}>TAAU (Native)</option>
            </select>
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Upscaling Mode ${modifiedDot(c.upscaling_mode !== DEFAULT_CORE.upscaling_mode)}</div>
            </div>
            <select class="select" data-core="upscaling_mode">
              <option value="native" ${c.upscaling_mode === 'native' ? 'selected' : ''}>Native / DLAA</option>
              <option value="quality" ${c.upscaling_mode === 'quality' ? 'selected' : ''}>Quality</option>
              <option value="balanced" ${c.upscaling_mode === 'balanced' ? 'selected' : ''}>Balanced</option>
              <option value="performance" ${c.upscaling_mode === 'performance' ? 'selected' : ''}>Performance</option>
            </select>
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Sharpness (${c.sharpness}%) ${modifiedDot(c.sharpness !== DEFAULT_CORE.sharpness)}</div>
            </div>
            <input type="range" min="0" max="100" value="${c.sharpness}" class="range-input" data-core-num="sharpness" />
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Frame Generation Type ${modifiedDot(c.frame_gen_type !== DEFAULT_CORE.frame_gen_type)}</div>
            </div>
            <select class="select" data-core="frame_gen_type">
              <option value="off" ${c.frame_gen_type === 'off' ? 'selected' : ''}>Off</option>
              <option value="auto" ${c.frame_gen_type === 'auto' ? 'selected' : ''}>Auto</option>
              <option value="dlss_fg" ${c.frame_gen_type === 'dlss_fg' ? 'selected' : ''}>DLSS FG</option>
              <option value="fsr_fg" ${c.frame_gen_type === 'fsr_fg' ? 'selected' : ''}>FSR FG</option>
              <option value="xess_fg" ${c.frame_gen_type === 'xess_fg' ? 'selected' : ''}>XeSS FG</option>
            </select>
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">MFG Unlocker ${modifiedDot(c.frame_gen_unlock !== DEFAULT_CORE.frame_gen_unlock)}</div>
              <div class="setting-hint">Unlock multi-frame generation tiers</div>
            </div>
            <input type="checkbox" class="toggle" data-core-bool="frame_gen_unlock" ${c.frame_gen_unlock ? 'checked' : ''} />
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">NVIDIA Reflex ${modifiedDot(c.nvidia_reflex !== DEFAULT_CORE.nvidia_reflex)}</div>
            </div>
            <select class="select" data-core="nvidia_reflex">
              <option value="off" ${c.nvidia_reflex === 'off' ? 'selected' : ''}>Off</option>
              <option value="on" ${c.nvidia_reflex === 'on' ? 'selected' : ''}>On</option>
              <option value="on+boost" ${c.nvidia_reflex === 'on+boost' ? 'selected' : ''}>On + Boost</option>
            </select>
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Reflex Frame Warp ${modifiedDot(c.reflex_frame_warp !== DEFAULT_CORE.reflex_frame_warp)}</div>
            </div>
            <input type="checkbox" class="toggle" data-core-bool="reflex_frame_warp" ${c.reflex_frame_warp ? 'checked' : ''} />
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Skip Intro Videos ${modifiedDot(c.skip_intro !== DEFAULT_CORE.skip_intro)}</div>
              <div class="setting-hint">Pass --skip-intro to jump past opening videos on launch</div>
            </div>
            <input type="checkbox" class="toggle" data-core-bool="skip_intro" ${c.skip_intro ? 'checked' : ''} />
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Texture Quality ${modifiedDot(c.texture_quality !== DEFAULT_CORE.texture_quality)}</div>
            </div>
            <select class="select" data-core="texture_quality">
              <option value="low" ${c.texture_quality === 'low' ? 'selected' : ''}>Low</option>
              <option value="medium" ${c.texture_quality === 'medium' ? 'selected' : ''}>Medium</option>
              <option value="high" ${c.texture_quality === 'high' ? 'selected' : ''}>High</option>
              <option value="ultra" ${c.texture_quality === 'ultra' ? 'selected' : ''}>Ultra</option>
            </select>
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Draw Distance Scale (${c.draw_distance_scale}%) ${modifiedDot(c.draw_distance_scale !== DEFAULT_CORE.draw_distance_scale)}</div>
            </div>
            <input type="range" min="50" max="150" value="${c.draw_distance_scale}" class="range-input" data-core-num="draw_distance_scale" />
          </div>
          <div class="setting-row">
            <div class="setting-label-wrap">
              <div class="setting-label">Crowd & Traffic Density (${c.crowd_traffic_density}%) ${modifiedDot(c.crowd_traffic_density !== DEFAULT_CORE.crowd_traffic_density)}</div>
            </div>
            <input type="range" min="50" max="150" value="${c.crowd_traffic_density}" class="range-input" data-core-num="crowd_traffic_density" />
          </div>
        </div>

        <div class="card">
          <button class="collapsible-header" data-action="toggle-exp">
            <span>Experimental → Neural Rendering (DLSS 5)</span>
            <span class="pill ${nr.enabled ? 'cyan' : ''}">${nr.enabled ? 'Enabled' : 'Off'}</span>
          </button>
          ${
            state.showExperimental
              ? `<div style="margin-top:10px;">
                  <div class="setting-row">
                    <div class="setting-label-wrap">
                      <div class="setting-label">Enable Neural Rendering</div>
                      <div class="setting-hint">Default off. Expands 8 neural post-reconstruction sub-controls.</div>
                    </div>
                    <input type="checkbox" class="toggle" data-nr-bool="enabled" ${nr.enabled ? 'checked' : ''} />
                  </div>
                  ${
                    nr.enabled
                      ? `
                    <div class="setting-row"><span class="setting-label">Preset</span>
                      <select class="select" data-nr="preset">
                        <option value="subtle" ${nr.preset === 'subtle' ? 'selected' : ''}>Subtle</option>
                        <option value="balanced" ${nr.preset === 'balanced' ? 'selected' : ''}>Balanced</option>
                        <option value="cinematic" ${nr.preset === 'cinematic' ? 'selected' : ''}>Cinematic</option>
                      </select>
                    </div>
                    ${(['strength', 'temporal_stability', 'lighting_reconstruction', 'skin_detail', 'foliage_detail', 'reflection_boost', 'sharpen', 'color_fidelity'] as const)
                      .map(
                        (k) => `<div class="setting-row"><span class="setting-label">${cap(k.replace(/_/g, ' '))} (${nr[k]}%)</span>
                        <input type="range" min="0" max="100" value="${nr[k]}" class="range-input" data-nr-num="${k}" /></div>`,
                      )
                      .join('')}
                    `
                      : ''
                  }
                </div>`
              : ''
          }
        </div>

        <div class="card">
          <button class="collapsible-header" data-action="toggle-adv">
            <span>Advanced Frame Pacing, GPU Guards & Shader Cuts</span>
            <span class="pill">${state.showAdvancedGpu ? 'Hide' : 'Show'}</span>
          </button>
          ${
            state.showAdvancedGpu
              ? `<div style="margin-top:10px;">
                  <div class="setting-row"><span class="setting-label">Smooth Frame Pacing</span><input type="checkbox" class="toggle" data-fp-bool="smooth_enabled" ${cfg.frame_pacing.smooth_enabled ? 'checked' : ''} /></div>
                  <div class="setting-row"><span class="setting-label">Waitable Timer</span><input type="checkbox" class="toggle" data-fp-bool="waitable_timer" ${cfg.frame_pacing.waitable_timer ? 'checked' : ''} /></div>
                  <div class="setting-row"><span class="setting-label">AMD Indirect Guard ${modifiedDot(cfg.gpu.indirect_guard)}</span><input type="checkbox" class="toggle" data-gpu-bool="indirect_guard" ${cfg.gpu.indirect_guard ? 'checked' : ''} /></div>
                  <div class="setting-row"><span class="setting-label">Allow VRAM Spill</span><input type="checkbox" class="toggle" data-gpu-bool="vram_spill_allowed" ${cfg.gpu.vram_spill_allowed ? 'checked' : ''} /></div>
                  <div class="setting-row"><span class="setting-label">DirectStorage zlib Store</span><input type="checkbox" class="toggle" data-gpu-bool="dstorage_store_zlib" ${cfg.gpu.dstorage_store_zlib ? 'checked' : ''} /></div>
                  <div style="margin-top:10px;font-size:12px;color:var(--fg-muted);">Shader Cut Toggles (A/B)</div>
                  ${(state.ws?.cut_toggles_available || [])
                    .map(
                      (cut) => `<div class="setting-row"><span class="setting-label">${esc(cut)}</span>
                        <input type="checkbox" class="toggle" data-cut="${esc(cut)}" ${cfg.shaders.cut_toggles.includes(cut) ? 'checked' : ''} /></div>`,
                    )
                    .join('')}
                </div>`
              : ''
          }
        </div>
      </div>

      <aside class="vram-sticky">
        <div class="card">
          <div class="card-title">VRAM Budget</div>
          <div class="card-desc">${esc(state.hw?.gpu_name || 'Detecting GPU…')}</div>
          <div style="display:flex;justify-content:space-between;font-weight:700;font-size:13px;">
            <span>${est.toFixed(1)} GB est.</span>
            <span style="color:var(--fg-muted);">${totalVram.toFixed(1)} GB total</span>
          </div>
          <div class="vram-bar-track">
            <div class="vram-bar-fill ${pct > 85 ? 'high' : ''}" style="width:${pct}%"></div>
          </div>
          <div style="font-size:11.5px;color:var(--fg-subtle);">
            RAM: ${esc(state.hw?.ram_total_gb ?? 32)} GB · ReBAR: ${esc(state.hw?.rebar_status || 'Auto')}
          </div>
        </div>
      </aside>
    </div>
  `
}

function renderAutoScaler(): string {
  const cfg = state.cfg
  if (!cfg) return '<div class="card">Loading…</div>'
  const a = cfg.autoscaler
  return `
    <div class="page-header">
      <div>
        <div class="page-title">Auto-Scaler</div>
        <div class="page-sub">DarkVoid exclusive per-scene dynamic headroom controller driven by frame time & hitch telemetry.</div>
      </div>
      <button class="btn btn-primary" data-action="save-cfg">Save Settings</button>
    </div>
    <div class="card">
      <div class="setting-row">
        <div class="setting-label-wrap">
          <div class="setting-label">Enable Dynamic Auto-Scaler</div>
          <div class="setting-hint">Experimental — smoothly adjusts render scale under sustained GPU load.</div>
        </div>
        <input type="checkbox" class="toggle" data-as-bool="enabled" ${a.enabled ? 'checked' : ''} />
      </div>
      <div class="setting-row">
        <div class="setting-label">Target FPS (${a.target_fps})</div>
        <input type="range" min="30" max="120" step="5" value="${a.target_fps}" class="range-input" data-as-num="target_fps" />
      </div>
      <div class="setting-row">
        <div class="setting-label">Min Render Scale (${a.min_render_scale_pct}%)</div>
        <input type="range" min="40" max="95" step="5" value="${a.min_render_scale_pct}" class="range-input" data-as-num="min_render_scale_pct" />
      </div>
      <div class="setting-row">
        <div class="setting-label">Max Render Scale (${a.max_render_scale_pct}%)</div>
        <input type="range" min="55" max="100" step="5" value="${a.max_render_scale_pct}" class="range-input" data-as-num="max_render_scale_pct" />
      </div>
      <div class="scale-track">
        <div class="scale-fill" style="left:${a.min_render_scale_pct}%;width:${Math.max(2, a.max_render_scale_pct - a.min_render_scale_pct)}%;"></div>
      </div>
      <div class="grid-2">
        <div class="setting-row">
          <span class="setting-label">Hysteresis (${a.hysteresis_frames} frames)</span>
          <input type="range" min="60" max="360" step="30" value="${a.hysteresis_frames}" class="range-input" data-as-num="hysteresis_frames" />
        </div>
        <div class="setting-row">
          <span class="setting-label">Cooldown (${a.cooldown_frames} frames)</span>
          <input type="range" min="60" max="480" step="30" value="${a.cooldown_frames}" class="range-input" data-as-num="cooldown_frames" />
        </div>
      </div>
    </div>
  `
}

function renderMods(): string {
  return `
    <div class="page-header">
      <div>
        <div class="page-title">Mods & Hooks</div>
        <div class="page-sub">Proxy-free C ABI loader (darkvoid_on_title_mapped) + managed VISE 0.6.0 adapter.</div>
      </div>
      <div style="display:flex;gap:8px;">
        <button class="btn btn-primary" data-action="refresh-mods">Scan Mods</button>
        <button class="btn" data-action="open-folder" data-target="mods">Open Mods Folder</button>
      </div>
    </div>
    <div class="card">
      <div class="console-box">${esc(state.modsText)}</div>
    </div>
  `
}

function renderSaves(): string {
  return `
    <div class="page-header">
      <div>
        <div class="page-title">Saves</div>
        <div class="page-sub">Saves location: ${esc(state.paths?.saves_dir || state.ws?.saves_dir || '')} <button class="btn btn-sm btn-ghost" data-action="goto-paths" style="margin-inline-start:6px;padding:2px 8px;">Change</button></div>
      </div>
      <div style="display:flex;gap:8px;">
        <button class="btn btn-primary" data-action="open-import-saves">Import Saves</button>
        <button class="btn" data-action="backup-saves">Backup Saves</button>
        <button class="btn" data-action="refresh-saves">Refresh</button>
        <button class="btn" data-action="open-folder" data-target="save">Open Saves Folder</button>
      </div>
    </div>
    <div class="card">
      ${
        state.saves.length === 0
          ? '<div class="card-desc" style="margin:0;">No save files found in portable data\\save yet. Click <strong>Import Saves</strong> to safely copy saves from LARP, VODKA, or Kelvaroq.</div>'
          : state.saves
              .map(
                (s) => `<div class="setting-row">
                  <div class="setting-label">${esc(s.name)}</div>
                  <div class="setting-hint">${(s.size_bytes / 1024).toFixed(1)} KB · ${esc(s.modified)}</div>
                </div>`,
              )
              .join('')
      }
    </div>
  `
}

function formatBytes(b: number): string {
  if (b < 1024) return `${b} B`
  if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`
  return `${(b / (1024 * 1024)).toFixed(2)} MB`
}

function renderImportModal(): string {
  if (!state.showImportModal) return ''
  return `
    <div class="modal-backdrop">
      <div class="modal">
        <div class="modal-header">
          <div>
            <div class="card-title" style="margin:0;">Import External Saves</div>
            <div class="page-sub">Safely copies into data\\save (backs up existing saves first; originals are never modified).</div>
          </div>
          <button class="btn btn-sm btn-ghost" data-action="close-import-saves">Close</button>
        </div>
        <div class="modal-body">
          ${
            state.importScanning
              ? '<div class="card-desc" style="margin:0;">Scanning LARP, VODKA, and Kelvaroq save locations…</div>'
              : state.externalSaves.length === 0
                ? '<div class="card-desc" style="margin:0;">No external saves detected automatically. Use <strong>Browse Custom Folder…</strong> below to select one manually.</div>'
                : state.externalSaves
                    .map(
                      (c) => `
                  <button class="save-candidate ${state.selectedSavePath === c.source_path ? 'selected' : ''}" data-select-save="${esc(c.source_path)}">
                    <div style="display:flex;flex-direction:column;gap:3px;min-width:0;">
                      <div style="display:flex;align-items:center;gap:8px;">
                        <span class="source-badge">${esc(c.source_name)}</span>
                        <span style="font-weight:600;font-size:12.5px;">Title ${esc(c.title_id)}</span>
                      </div>
                      <div class="setting-hint" style="word-break:break-all;">${esc(c.source_path)}</div>
                    </div>
                    <div style="text-align:right;white-space:nowrap;">
                      <div style="font-size:12px;font-weight:600;">${c.file_count} file(s) · ${formatBytes(c.total_size_bytes)}</div>
                      <div class="setting-hint">${esc(c.last_modified)}</div>
                    </div>
                  </button>`,
                    )
                    .join('')
          }
        </div>
        <div class="modal-footer">
          <button class="btn" data-action="browse-custom-save">Browse Custom Folder…</button>
          <div style="display:flex;gap:8px;">
            <button class="btn btn-ghost" data-action="close-import-saves">Cancel</button>
            <button class="btn btn-primary" data-action="port-selected-save" ${!state.selectedSavePath ? 'disabled' : ''}>Port Selected Save</button>
          </div>
        </div>
      </div>
    </div>
  `
}

function renderBenchmark(): string {
  return `
    <div class="page-header">
      <div>
        <div class="page-title">Benchmark (VIrage 0.7.3.post1)</div>
        <div class="page-sub">Bracketed sweep planner & hitch-phase telemetry validator.</div>
      </div>
      <div style="display:flex;gap:8px;">
        <button class="btn btn-primary" data-action="bench-mock">Run Mock Baseline</button>
        <button class="btn" data-action="bench-sweep">Sweep DLSS / FSR / XeSS</button>
      </div>
    </div>
    <div class="card">
      <div class="console-box">${esc(state.benchText || 'Click a benchmark button above to generate a VIrage 0.7.3.post1 report.')}</div>
    </div>
  `
}

function renderSystem(): string {
  const rep = state.depReport
  const missingCount = rep ? rep.missing + rep.mismatch : 0
  const progPct =
    state.depProgress && state.depProgress.total > 0
      ? Math.round((state.depProgress.done / state.depProgress.total) * 100)
      : 0

  return `
    <div class="page-header">
      <div>
        <div class="page-title">System</div>
        <div class="page-sub">Dependencies, SHA-256 SDK installer, NVIDIA profile, DXCache trimmer, theme & language.</div>
      </div>
    </div>

    <div class="card">
      <div class="card-title">
        <span>Updates ${
          state.updateInfo?.update_available
            ? `<span class="pill cyan" style="margin-inline-start:8px;">${esc(state.updateInfo.latest_version || 'New')} available</span>`
            : state.updateInfo
              ? `<span class="pill ok" style="margin-inline-start:8px;">v${esc(state.updateInfo.current_version)}</span>`
              : ''
        }</span>
        <div style="display:flex;gap:8px;">
          <button class="btn btn-sm" data-action="check-updates" ${state.checkingUpdate || state.installingUpdate ? 'disabled' : ''}>${state.checkingUpdate ? 'Checking…' : 'Check for Updates'}</button>
          ${
            state.updateInfo?.update_available && state.updateInfo.latest_version
              ? `<button class="btn btn-sm btn-primary" data-action="install-update" ${state.installingUpdate ? 'disabled' : ''}>${
                  state.installingUpdate
                    ? state.updateProgress?.stage === 'verifying'
                      ? 'Verifying…'
                      : state.updateProgress?.stage === 'applying' || state.updateProgress?.stage === 'restarting'
                        ? 'Restarting…'
                        : `Updating… ${state.updateProgress?.percent ?? 0}%`
                    : `Update: ${esc(state.updateInfo.latest_version)}`
                }</button>`
              : ''
          }
        </div>
      </div>
      <div class="card-desc" style="margin:4px 0 0;">${esc(state.updateInfo?.message || 'Checks GitHub Releases (sakfi/DarkVoid) for newer builds.')}</div>
    </div>

    <div class="card">
      <div class="card-title">
        <span>Dependencies & Runtimes ${rep ? `<span class="pill ${missingCount === 0 ? 'ok' : 'warn'}" style="margin-inline-start:8px;">ok=${rep.ok}, missing=${rep.missing}, mismatch=${rep.mismatch}, total=${rep.total}</span>` : ''}</span>
        <div style="display:flex;gap:8px;">
          <button class="btn btn-sm" data-action="check-deps" ${state.depBusy ? 'disabled' : ''}>Check All</button>
          <button class="btn btn-sm btn-primary" data-action="install-missing-deps" ${missingCount === 0 || state.depBusy ? 'disabled' : ''}>Install Missing (${missingCount})</button>
          <button class="btn btn-sm btn-ghost" data-action="copy-dep-report" ${!rep ? 'disabled' : ''}>Copy Report</button>
        </div>
      </div>

      ${
        state.depProgress
          ? `<div style="margin:10px 0;">
              <div class="setting-hint">${esc(state.depProgress.message)}</div>
              <div class="vram-bar-track" style="margin:6px 0 0;"><div class="vram-bar-fill" style="width:${progPct}%"></div></div>
            </div>`
          : ''
      }

      ${
        rep
          ? `
        <div class="grid-3" style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px;margin:12px 0;">
          ${rep.prereqs
            .map(
              (p) => `<div class="metric-box" style="padding:10px;">
                <div class="metric-label">${esc(p.name)}</div>
                <div style="display:flex;align-items:center;justify-content:space-between;margin-top:4px;">
                  <span style="font-size:12px;color:var(--fg-muted);">${esc(p.detail)}</span>
                  <span class="dep-status ${p.status === 'ok' ? 'ok' : 'missing'}" style="min-width:50px;">${esc(p.status)}</span>
                </div>
              </div>`,
            )
            .join('')}
        </div>
        <div class="dep-list">
          ${rep.rows
            .map(
              (r) => `<div class="dep-row">
                <div style="display:flex;align-items:center;gap:12px;min-width:0;">
                  <span class="dep-status ${r.status}">${esc(r.status)}</span>
                  <div style="min-width:0;">
                    <div style="font-weight:600;font-size:12.5px;">${esc(r.name)} ${r.optional ? '<span class="setting-hint">(optional)</span>' : ''}</div>
                    <div class="setting-hint">${esc(r.relative_path)} · ${esc(r.expected_version)}</div>
                  </div>
                </div>
                ${
                  r.status !== 'ok'
                    ? `<button class="btn btn-sm" data-install-dep="${esc(r.id)}" ${state.depBusy ? 'disabled' : ''}>${r.status === 'mismatch' ? 'Repair' : 'Install'}</button>`
                    : '<span class="setting-hint">SHA-256 OK</span>'
                }
              </div>`,
            )
            .join('')}
        </div>`
          : '<div class="card-desc" style="margin:8px 0 0;">Click <strong>Check All</strong> to verify all 19 SDK DLLs and Windows prerequisites.</div>'
      }
    </div>

      <div class="card">
        <div class="card-title">
          <span>Storage &amp; Locations</span>
          <div style="display:flex;gap:8px;">
            <button class="btn btn-sm btn-ghost" data-action="reset-paths">Reset Defaults</button>
            <button class="btn btn-sm btn-primary" data-action="save-paths">Save Locations</button>
          </div>
        </div>
        <div class="card-desc">Every folder below is configurable and stored in <code>paths.json</code> beside <code>DarkVoid.exe</code> (no hardcoded drive paths).</div>
        ${
          state.paths
            ? (
                [
                  ['data_dir', 'Data Root', 'data'],
                  ['saves_dir', 'Saves (LARP_DATA_DIR)', 'save'],
                  ['shaders_dir', 'Shaders Folder', 'shaders'],
                  ['pipelines_dir', 'Pipeline (PSO) Cache', 'pipelines'],
                  ['zlib_cache_dir', 'Zlib / DirectStorage Cache', 'zlib'],
                  ['artwork_dir', 'Artwork Cache', 'artwork'],
                  ['mods_dir', 'Mods Folder', 'mods'],
                  ['logs_dir', 'Logs Folder', 'logs'],
                  ['runtime_dir', 'Runtime / SDK Folder', 'dist'],
                ] as [keyof LauncherPaths, string, string][]
              )
                .map(
                  ([key, label, openTarget]) => `
                  <div class="setting-row" style="gap:8px;">
                    <div class="setting-label" style="min-width:190px;font-size:12px;">${esc(label)}</div>
                    <input class="input" style="flex:1;font-family:ui-monospace,Consolas,monospace;font-size:11.5px;" data-path-key="${esc(key)}" value="${esc(String(state.paths![key] ?? ''))}" />
                    <button class="btn btn-sm" data-browse-path="${esc(key)}">Browse…</button>
                    <button class="btn btn-sm btn-ghost" data-action="open-folder" data-target="${esc(openTarget)}">Open</button>
                  </div>`,
                )
                .join('')
            : '<div class="card-desc">Loading paths…</div>'
        }
        <div class="setting-row" style="gap:8px;margin-top:6px;">
          <div class="setting-label" style="min-width:190px;font-size:12px;">Verified SDK Fallback Dirs</div>
          <input class="input" style="flex:1;font-family:ui-monospace,Consolas,monospace;font-size:11.5px;" id="fallback-sdk-input" placeholder="Optional comma-separated folders checked by SHA-256" value="${esc((state.paths?.fallback_sdk_dirs ?? []).join(', '))}" />
        </div>
      </div>

      <div class="card">
        <div class="card-title">Appearance & Language</div>
        <div class="setting-row">
          <span class="setting-label">Theme</span>
          <select class="select" id="theme-select">
            ${THEME_PRESETS.map((th) => `<option value="${esc(th.id)}" ${state.themeId === th.id ? 'selected' : ''}>${esc(th.name)}</option>`).join('')}
          </select>
        </div>
        <div class="setting-row">
          <span class="setting-label">Language (13 packs)</span>
          <select class="select" id="lang-select">
            ${LOCALE_OPTIONS.map((l) => `<option value="${esc(l.code)}" ${state.locale === l.code ? 'selected' : ''}>${esc(l.label)}</option>`).join('')}
          </select>
        </div>
      </div>

    <div class="card">
      <div class="card-title">NVIDIA Profile & DXCache Trimmer
        <div style="display:flex;gap:8px;">
          <button class="btn btn-sm" data-action="nv-status">NV Status</button>
          <button class="btn btn-sm btn-primary" data-action="nv-apply">Apply Profile</button>
          <button class="btn btn-sm" data-action="dx-dry">DXCache Dry Run</button>
        </div>
      </div>
      <div class="console-box">${esc(state.nvText || state.dxcacheText || 'Select a driver or DXCache diagnostic action above.')}</div>
    </div>
  `
}

function renderLogs(): string {
  return `
    <div class="page-header">
      <div>
        <div class="page-title">Logs</div>
        <div class="page-sub">Engine, watchdog, and diagnostic output from ${esc(state.ws?.data_dir || 'data')}\\logs.</div>
      </div>
      <div style="display:flex;gap:8px;">
        <button class="btn btn-primary" data-action="refresh-logs">Refresh</button>
        <button class="btn" data-action="open-folder" data-target="logs">Open Logs Folder</button>
      </div>
    </div>
    <div class="card">
      <div class="console-box">${esc(state.logsText || 'Loading logs…')}</div>
    </div>
  `
}

function renderContent(): string {
  const locked = !hasSelectedGame()
  switch (state.tab) {
    case 'library':
      return renderLibrary()
    case 'warmup':
      return locked ? renderNoGameGate('Warm-up') : renderWarmup()
    case 'mods':
      return locked ? renderNoGameGate('Mods & Hooks') : renderMods()
    case 'graphics':
      return locked ? renderNoGameGate('Graphics') : renderGraphics()
    case 'autoscaler':
      return locked ? renderNoGameGate('Auto-Scaler') : renderAutoScaler()
    case 'saves':
      return locked ? renderNoGameGate('Saves') : renderSaves()
    case 'benchmark':
      return locked ? renderNoGameGate('Benchmark') : renderBenchmark()
    case 'system':
      return renderSystem()
    case 'logs':
      return renderLogs()
  }
}

let shellMounted = false
let lastAnimatedTab: TabId | null = null

function updateNavIndicator() {
  const nav = document.querySelector<HTMLElement>('.nav-list')
  const indicator = document.querySelector<HTMLElement>('.nav-indicator')
  const activeBtn = document.querySelector<HTMLButtonElement>(`.nav-item[data-tab="${state.tab}"]`)
  if (!nav || !indicator || !activeBtn) return
  const navRect = nav.getBoundingClientRect()
  const btnRect = activeBtn.getBoundingClientRect()
  indicator.style.transform = `translateY(${Math.round(btnRect.top - navRect.top)}px)`
  indicator.style.height = `${Math.round(btnRect.height)}px`
  indicator.style.opacity = '1'
}

function updateDynamicShell() {
  const ready = isWarmupFullyReady()
  const NAV_LABELS: Record<TabId, string> = {
    library: 'Library',
    warmup: 'Warm-up',
    mods: 'Mods',
    graphics: 'Graphics',
    autoscaler: 'Auto-Scaler',
    saves: 'Saves',
    benchmark: 'Benchmark',
    system: 'System',
    logs: 'Logs',
  }
  document.querySelectorAll<HTMLButtonElement>('.nav-item[data-tab]').forEach((btn) => {
    const id = btn.dataset.tab as TabId
    btn.classList.toggle('active', id === state.tab)
    const labelEl = btn.querySelector('.nav-item-left span')
    if (labelEl) labelEl.textContent = t(NAV_LABELS[id])
    if (id === 'warmup') {
      const dot = btn.querySelector('.dot')
      if (dot) dot.className = `dot ${warmupDotClass()}`
    } else if (id === 'mods') {
      const badge = btn.querySelector('.nav-badge')
      if (badge) badge.textContent = String(state.modsCount)
    }
  })

  const statusDot = document.querySelector('.status-card-title .dot')
  if (statusDot) statusDot.className = `dot ${state.ws?.engine_present ? 'ok' : 'warn'}`
  const statusLines = document.querySelectorAll('.status-card-line')
  if (statusLines[0]) statusLines[0].textContent = state.ws?.detected_build || 'Series X 1.0.2.1 · 7952987A'
  if (statusLines[1]) statusLines[1].textContent = state.ws?.launcher_version || ''

  const hasGame = hasSelectedGame()
  const bottomDot = document.querySelector('.bottombar-summary .dot')
  if (bottomDot) bottomDot.className = `dot ${hasGame ? (ready ? 'ok' : 'cyan') : 'warn'}`
  const bottomText = document.querySelector('.bottombar-summary span:last-child')
  if (bottomText) bottomText.textContent = activeProfileSummary()

  const playBtn = document.querySelector<HTMLButtonElement>('.bottombar-actions [data-action="play"]')
  if (playBtn) playBtn.disabled = !hasGame
  const dryBtn = document.querySelector<HTMLButtonElement>('.bottombar-actions [data-action="dry-run"]')
  if (dryBtn) dryBtn.disabled = !hasGame

  const updBtn = document.getElementById('sidebar-update-btn') as HTMLButtonElement | null
  if (updBtn) {
    updBtn.disabled = state.checkingUpdate || state.installingUpdate
    if (state.installingUpdate) {
      const stage = state.updateProgress?.stage
      updBtn.className = 'btn btn-sm btn-primary'
      updBtn.textContent =
        stage === 'verifying'
          ? 'Verifying…'
          : stage === 'applying' || stage === 'restarting'
            ? 'Restarting…'
            : `Updating… ${state.updateProgress?.percent ?? 0}%`
    } else if (state.checkingUpdate) {
      updBtn.className = 'btn btn-sm btn-ghost'
      updBtn.textContent = 'Checking…'
    } else if (state.updateInfo?.update_available && state.updateInfo.latest_version) {
      updBtn.className = 'btn btn-sm btn-primary'
      updBtn.dataset.action = 'install-update'
      updBtn.textContent = `Update: ${state.updateInfo.latest_version}`
    } else {
      updBtn.className = 'btn btn-sm btn-ghost'
      updBtn.dataset.action = 'check-updates'
      updBtn.textContent = 'Check for Updates'
    }
  }

  requestAnimationFrame(updateNavIndicator)
}

function render() {
  const app = document.getElementById('app')
  if (!app) return
  const ready = isWarmupFullyReady()

  if (!shellMounted) {
    const navItems: { id: TabId; label: string; extra?: string }[] = [
      { id: 'library', label: 'Library' },
      { id: 'warmup', label: 'Warm-up', extra: `<span class="dot ${ready ? 'ok' : 'warn'}"></span>` },
      { id: 'mods', label: 'Mods', extra: `<span class="nav-badge">${state.modsCount}</span>` },
      { id: 'graphics', label: 'Graphics' },
      { id: 'autoscaler', label: 'Auto-Scaler' },
      { id: 'saves', label: 'Saves' },
      { id: 'benchmark', label: 'Benchmark' },
      { id: 'system', label: 'System' },
      { id: 'logs', label: 'Logs' },
    ]

    app.innerHTML = `
      <div class="shell">
        <aside class="sidebar">
          <div class="brand">
            <img class="brand-icon" src="/darkvoid-icon.png" alt="DarkVoid" />
            <div class="brand-title">DARKVOID</div>
          </div>
          <nav class="nav-list">
            <div class="nav-indicator" aria-hidden="true"></div>
            ${navItems
              .map(
                (item) => `
              <button class="nav-item ${state.tab === item.id ? 'active' : ''}" data-tab="${item.id}">
                <span class="nav-item-left">${ICONS[item.id]}<span>${esc(t(item.label))}</span></span>
                ${item.extra ?? ''}
              </button>`,
              )
              .join('')}
          </nav>
          <div class="status-card">
            <div class="status-card-title">
              <span>STATUS</span>
              <span class="dot ${state.ws?.engine_present ? 'ok' : 'warn'}"></span>
            </div>
            <div class="status-card-line">${esc(state.ws?.detected_build || 'Series X 1.0.2.1 · 7952987A')}</div>
            <div class="status-card-line">${esc(state.ws?.launcher_version || '')}</div>
            <button class="btn btn-sm btn-ghost" data-action="check-updates" style="margin-top:6px;width:100%;font-size:11px;padding:4px 8px;" id="sidebar-update-btn">Check for Updates</button>
          </div>
        </aside>

        <header class="topbar">
          <div class="search-wrap">
            <svg class="search-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="8"/><path d="M21 21l-4.35-4.35"/></svg>
            <input class="search-input" id="global-search" placeholder="Search your library" value="${esc(state.search)}" />
            <span class="kbd-pill">Ctrl K</span>
          </div>
          <div class="topbar-actions">
            <button class="btn btn-sm" data-action="add-game">+ Add games</button>
          </div>
        </header>

        <main class="main" id="main-content"></main>

        <footer class="bottombar">
          <div class="bottombar-summary">
            <span class="dot ${ready ? 'ok' : 'cyan'}"></span>
            <span>${esc(activeProfileSummary())}</span>
          </div>
          <div class="bottombar-actions">
            <button class="btn" data-action="dry-run">Dry Run</button>
            <button class="btn btn-primary" data-action="play">PLAY</button>
          </div>
        </footer>
      </div>
      <div id="modal-root"></div>
      <div id="toast-root"></div>
    `
    shellMounted = true
    window.addEventListener('resize', updateNavIndicator)
  }

  const main = document.getElementById('main-content')
  if (main) {
    const animate = lastAnimatedTab !== state.tab
    main.innerHTML = `<div class="${animate ? 'view-enter' : ''}">${renderContent()}</div>`
    lastAnimatedTab = state.tab
  }

  const modalRoot = document.getElementById('modal-root')
  if (modalRoot) modalRoot.innerHTML = renderImportModal()

  const toastRoot = document.getElementById('toast-root')
  if (toastRoot) toastRoot.innerHTML = state.toast ? `<div class="toast">${esc(state.toast)}</div>` : ''

  updateDynamicShell()
  bindEvents()
}

function bindEvents() {
  document.querySelectorAll<HTMLButtonElement>('[data-tab]').forEach((btn) => {
    btn.onclick = () => {
      state.tab = btn.dataset.tab as TabId
      render()
    }
  })

  const search = document.getElementById('global-search') as HTMLInputElement | null
  if (search) {
    search.oninput = () => {
      state.search = search.value
      if (state.tab !== 'library') state.tab = 'library'
      render()
      const next = document.getElementById('global-search') as HTMLInputElement | null
      if (next) {
        next.focus()
        next.setSelectionRange(next.value.length, next.value.length)
      }
    }
  }

  document.querySelectorAll<HTMLButtonElement>('[data-select-game]').forEach((el) => {
    el.onclick = async () => {
      if (!state.lib) return
      state.lib.selected_id = el.dataset.selectGame || state.lib.selected_id
      await invoke('save_library', { state: state.lib })
      render()
    }
  })

  const sortSel = document.getElementById('sort-games') as HTMLSelectElement | null
  if (sortSel) {
    sortSel.onchange = async () => {
      if (!state.lib) return
      state.lib.sort_by = sortSel.value
      await invoke('save_library', { state: state.lib })
      render()
    }
  }

  const themeSel = document.getElementById('theme-select') as HTMLSelectElement | null
  if (themeSel) {
    themeSel.onchange = () => {
      state.themeId = themeSel.value
      localStorage.setItem('darkvoid.theme', state.themeId)
      applyTheme(state.themeId)
      render()
    }
  }

  const langSel = document.getElementById('lang-select') as HTMLSelectElement | null
  if (langSel) {
    langSel.onchange = async () => {
      state.locale = await setLocale(langSel.value)
      localStorage.setItem('darkvoid.locale', state.locale)
      render()
    }
  }

  document.querySelectorAll<HTMLSelectElement>('[data-core]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      ;(state.cfg.core as unknown as Record<string, string>)[el.dataset.core!] = el.value
      render()
    }
  })
  document.querySelectorAll<HTMLInputElement>('[data-core-num]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      ;(state.cfg.core as unknown as Record<string, number>)[el.dataset.coreNum!] = Number(el.value)
      render()
    }
  })
  document.querySelectorAll<HTMLInputElement>('[data-core-bool]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      ;(state.cfg.core as unknown as Record<string, boolean>)[el.dataset.coreBool!] = el.checked
      render()
    }
  })

  document.querySelectorAll<HTMLInputElement>('[data-nr-bool]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      state.cfg.neural_rendering.enabled = el.checked
      render()
    }
  })
  document.querySelectorAll<HTMLSelectElement>('[data-nr]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      state.cfg.neural_rendering.preset = el.value
      render()
    }
  })
  document.querySelectorAll<HTMLInputElement>('[data-nr-num]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      ;(state.cfg.neural_rendering as unknown as Record<string, number>)[el.dataset.nrNum!] = Number(el.value)
      render()
    }
  })

  document.querySelectorAll<HTMLInputElement>('[data-fp-bool]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      ;(state.cfg.frame_pacing as unknown as Record<string, boolean>)[el.dataset.fpBool!] = el.checked
    }
  })
  document.querySelectorAll<HTMLInputElement>('[data-gpu-bool]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      ;(state.cfg.gpu as unknown as Record<string, boolean>)[el.dataset.gpuBool!] = el.checked
      render()
    }
  })
  document.querySelectorAll<HTMLInputElement>('[data-cut]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      const cut = el.dataset.cut!
      const list = new Set(state.cfg.shaders.cut_toggles)
      if (el.checked) list.add(cut)
      else list.delete(cut)
      state.cfg.shaders.cut_toggles = [...list]
    }
  })

  document.querySelectorAll<HTMLInputElement>('[data-as-bool]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      state.cfg.autoscaler.enabled = el.checked
    }
  })
  document.querySelectorAll<HTMLInputElement>('[data-as-num]').forEach((el) => {
    el.onchange = () => {
      if (!state.cfg) return
      const key = el.dataset.asNum!
      ;(state.cfg.autoscaler as unknown as Record<string, number>)[key] = Number(el.value)
      if (state.cfg.autoscaler.min_render_scale_pct > state.cfg.autoscaler.max_render_scale_pct) {
        state.cfg.autoscaler.max_render_scale_pct = state.cfg.autoscaler.min_render_scale_pct
      }
      render()
    }
  })

  document.querySelectorAll<HTMLButtonElement>('[data-select-save]').forEach((el) => {
    el.onclick = () => {
      state.selectedSavePath = el.dataset.selectSave || ''
      render()
    }
  })

  document.querySelectorAll<HTMLButtonElement>('[data-install-dep]').forEach((el) => {
    el.onclick = async () => {
      const id = el.dataset.installDep
      if (!id) return
      state.depBusy = true
      state.depProgress = null
      render()
      try {
        state.depReport = await invoke<DependencyReport>('install_missing_dependencies', { ids: [id] })
        const row = state.depReport.rows.find((r) => r.id === id)
        if (row && row.status === 'ok') {
          notify(`Updated ${id} — ok=${state.depReport.ok}/${state.depReport.total}`)
        } else if (row && row.optional) {
          notify(`Skipped optional ${id} (not in public archive; use Verified SDK Fallback Dirs) — ok=${state.depReport.ok}/${state.depReport.total}`)
        } else {
          notify(`Failed to install ${id} — ok=${state.depReport.ok}/${state.depReport.total}`)
        }
      } catch (err) {
        notify(`Install failed: ${String(err)}`)
      } finally {
        state.depBusy = false
        render()
      }
    }
  })

  document.querySelectorAll<HTMLInputElement>('[data-path-key]').forEach((el) => {
    el.oninput = () => {
      if (!state.paths) return
      const key = el.dataset.pathKey as keyof LauncherPaths
      if (key !== 'fallback_sdk_dirs') {
        ;(state.paths[key] as string) = el.value
      }
    }
  })

  const fbInput = document.getElementById('fallback-sdk-input') as HTMLInputElement | null
  if (fbInput) {
    fbInput.oninput = () => {
      if (!state.paths) return
      state.paths.fallback_sdk_dirs = fbInput.value
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean)
    }
  }

  document.querySelectorAll<HTMLButtonElement>('[data-browse-path]').forEach((el) => {
    el.onclick = async () => {
      if (!state.paths) return
      const key = el.dataset.browsePath as keyof LauncherPaths
      if (key === 'fallback_sdk_dirs') return
      const picked = await open({ directory: true, multiple: false, title: `Select ${String(key)}` })
      if (typeof picked === 'string' && picked) {
        ;(state.paths[key] as string) = picked
        render()
      }
    }
  })

  document.querySelectorAll<HTMLButtonElement>('[data-action]').forEach((btn) => {
    btn.onclick = async () => {
      const action = btn.dataset.action!
      try {
        if (action === 'toggle-details') {
          state.showDetails = !state.showDetails
          render()
        } else if (action === 'toggle-exp') {
          state.showExperimental = !state.showExperimental
          render()
        } else if (action === 'toggle-adv') {
          state.showAdvancedGpu = !state.showAdvancedGpu
          render()
        } else if (action === 'goto-paths') {
          state.tab = 'system'
          render()
        } else if (action === 'save-paths' && state.paths) {
          state.paths = await invoke<LauncherPaths>('save_paths_config', { paths: state.paths })
          state.ws = await invoke<WorkspaceInfo>('get_workspace_info')
          state.saves = await invoke<SaveEntry[]>('list_saves')
          state.depReport = await invoke<DependencyReport>('check_dependencies')
          notify('Saved custom storage & folder locations')
        } else if (action === 'reset-paths') {
          state.paths = await invoke<LauncherPaths>('reset_paths_config')
          state.ws = await invoke<WorkspaceInfo>('get_workspace_info')
          state.saves = await invoke<SaveEntry[]>('list_saves')
          notify('Reset all locations to portable defaults')
        } else if (action === 'open-folder') {
          await invoke('open_folder', { target: btn.dataset.target || 'dist' })
        } else if (action === 'save-cfg' && state.cfg) {
          const msg = await invoke<string>('save_graphics_config', { cfg: state.cfg })
          notify(msg)
        } else if (action === 'auto-optimize' && state.cfg) {
          state.cfgUndo = JSON.parse(JSON.stringify(state.cfg))
          const [updated, summary] = await invoke<[GraphicsConfig, string]>('auto_optimize_config', { cfg: state.cfg })
          state.cfg = updated
          await invoke('save_graphics_config', { cfg: state.cfg })
          notify(summary)
        } else if (action === 'undo-optimize' && state.cfgUndo) {
          state.cfg = state.cfgUndo
          state.cfgUndo = null
          await invoke('save_graphics_config', { cfg: state.cfg })
          notify('Reverted to previous settings')
        } else if (action === 'play' || action === 'dry-run') {
          const g = selectedGame()
          if (!g) {
            notify('Select a game folder first')
            return
          }
          const consoleName = state.cfg?.core.console_profile === 'series_x' ? 'series-x' : 'series-s'
          const msg = await invoke<string>('launch_game', {
            gameExe: g.exe_path,
            console: consoleName,
            dryRun: action === 'dry-run',
          })
          notify(msg)
        } else if (action === 'browse-game' || action === 'add-game') {
          const picked = await open({
            directory: true,
            multiple: false,
            title: 'Select Game Folder (e.g., D:\\Grand Theft Auto VI\\Game)',
          })
          if (typeof picked === 'string' && picked) {
            await importGameFolder(picked)
          }
        } else if (action === 'warmup-run') {
          const mode = (document.getElementById('wu-mode') as HTMLSelectElement | null)?.value || 'essential'
          const incS = (document.getElementById('wu-shaders') as HTMLInputElement | null)?.checked ?? true
          const incP = (document.getElementById('wu-pipelines') as HTMLInputElement | null)?.checked ?? true
          const incW = (document.getElementById('wu-world') as HTMLInputElement | null)?.checked ?? true
          state.warmup = await invoke<WarmupState>('run_warmup', {
            mode,
            includeShaders: incS,
            includePipelines: incP,
            includeWorldPrep: incW,
          })
          notify('Warm-up complete')
        } else if (action === 'warmup-verify') {
          state.warmup = await invoke<WarmupState>('verify_warmup')
          notify(state.warmup.stage)
        } else if (action === 'warmup-rebuild') {
          const mode = (document.getElementById('wu-mode') as HTMLSelectElement | null)?.value || 'essential'
          state.warmup = await invoke<WarmupState>('rebuild_warmup', { mode })
          notify('Cache rebuilt')
        } else if (action === 'refresh-mods') {
          state.modsText = await invoke<string>('run_mods_list')
          state.modsCount = (state.modsText.match(/\.dll/gi) || []).length
          render()
        } else if (action === 'refresh-saves') {
          state.saves = await invoke<SaveEntry[]>('list_saves')
          render()
        } else if (action === 'backup-saves') {
          notify(await invoke<string>('backup_saves'))
        } else if (action === 'open-import-saves') {
          state.showImportModal = true
          state.importScanning = true
          state.externalSaves = []
          state.selectedSavePath = ''
          render()
          state.externalSaves = await invoke<ExternalSaveCandidate[]>('scan_external_saves')
          state.importScanning = false
          if (state.externalSaves.length > 0) {
            state.selectedSavePath = state.externalSaves[0].source_path
          }
          render()
        } else if (action === 'close-import-saves') {
          state.showImportModal = false
          render()
        } else if (action === 'browse-custom-save') {
          const picked = await open({
            directory: true,
            multiple: false,
            title: 'Select External Save Folder',
          })
          if (typeof picked === 'string' && picked) {
            state.externalSaves.unshift({
              source_name: 'Custom',
              source_path: picked,
              file_count: 1,
              total_size_bytes: 0,
              last_modified: 'Selected',
              last_modified_epoch: Math.floor(Date.now() / 1000),
              title_id: 'CUSTOM',
            })
            state.selectedSavePath = picked
            render()
          }
        } else if (action === 'port-selected-save' && state.selectedSavePath) {
          const res = await invoke<ImportSaveResult>('import_external_save', {
            sourcePath: state.selectedSavePath,
          })
          state.showImportModal = false
          state.saves = await invoke<SaveEntry[]>('list_saves')
          const bakNote = res.backup_path ? ' (existing saves backed up)' : ''
          notify(`Imported ${res.copied_files} file(s) (${formatBytes(res.total_size_bytes)})${bakNote}`)
        } else if (action === 'check-updates') {
          state.checkingUpdate = true
          render()
          try {
            state.updateInfo = await invoke<UpdateInfo>('check_for_updates')
            notify(state.updateInfo.message)
          } finally {
            state.checkingUpdate = false
            render()
          }
        } else if (action === 'install-update' && state.updateInfo?.latest_version) {
          state.installingUpdate = true
          state.updateProgress = { stage: 'downloading', percent: 0, message: 'Starting update…' }
          render()
          try {
            await invoke('install_update', { version: state.updateInfo.latest_version })
          } catch (err) {
            state.installingUpdate = false
            notify(`Update failed: ${String(err)}`)
            render()
          }
        } else if (action === 'open-release' && state.updateInfo?.release_url) {
          await invoke('open_release_url', { url: state.updateInfo.release_url })
        } else if (action === 'check-deps') {
          state.depBusy = true
          render()
          state.depReport = await invoke<DependencyReport>('check_dependencies')
          state.depBusy = false
          render()
        } else if (action === 'install-missing-deps') {
          state.depBusy = true
          state.depProgress = null
          render()
          try {
            state.depReport = await invoke<DependencyReport>('install_missing_dependencies', { ids: [] })
            notify(`Dependencies ready: ok=${state.depReport.ok}, missing=${state.depReport.missing}, mismatch=${state.depReport.mismatch}`)
          } finally {
            state.depBusy = false
            render()
          }
        } else if (action === 'copy-dep-report' && state.depReport) {
          const lines = [
            `DarkVoid Dependency Report: ok=${state.depReport.ok}, missing=${state.depReport.missing}, mismatch=${state.depReport.mismatch}, total=${state.depReport.total}`,
            ...state.depReport.rows.map((r) => `[${r.status.toUpperCase()}] ${r.relative_path} (${r.expected_version})`),
          ]
          await navigator.clipboard.writeText(lines.join('\n'))
          notify('Copied dependency report to clipboard')
        } else if (action === 'bench-mock') {
          state.benchText = await invoke<string>('run_benchmark', {
            console: state.cfg?.core.console_profile === 'series_x' ? 'series-x' : 'series-s',
            sweep: null,
            mock: true,
          })
          render()
        } else if (action === 'bench-sweep') {
          state.benchText = await invoke<string>('run_benchmark', {
            console: state.cfg?.core.console_profile === 'series_x' ? 'series-x' : 'series-s',
            sweep: 'upscaler',
            mock: false,
          })
          render()
        } else if (action === 'nv-status') {
          state.nvText = await invoke<string>('run_nvprofile_status')
          render()
        } else if (action === 'nv-apply') {
          state.nvText = await invoke<string>('run_nvprofile_apply')
          render()
        } else if (action === 'dx-dry') {
          state.nvText = await invoke<string>('run_dxcache_status', { dryRun: true })
          render()
        } else if (action === 'verify-sdk') {
          state.nvText = await invoke<string>('run_verify_runtimes')
          render()
        } else if (action === 'refresh-logs') {
          state.logsText = await invoke<string>('read_logs')
          render()
        }
      } catch (err) {
        notify(`Error: ${String(err)}`)
      }
    }
  })
}

window.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault()
    const el = document.getElementById('global-search') as HTMLInputElement | null
    el?.focus()
  }
})

async function bootstrap() {
  applyTheme(state.themeId)
  await setLocale(state.locale)
  render()
  try {
    const [ws, paths, hw, cfg, lib, warmup, saves, logs] = await Promise.all([
      invoke<WorkspaceInfo>('get_workspace_info'),
      invoke<LauncherPaths>('get_paths_config'),
      invoke<HardwareInfo>('detect_hardware'),
      invoke<GraphicsConfig>('load_graphics_config'),
      invoke<LibraryState>('load_library'),
      invoke<WarmupState>('get_warmup_status'),
      invoke<SaveEntry[]>('list_saves'),
      invoke<string>('read_logs'),
    ])
    state.ws = ws
    state.paths = paths
    state.hw = hw
    state.cfg = cfg
    state.lib = lib
    state.warmup = warmup
    state.saves = saves
    state.logsText = logs
    try {
      state.depReport = await invoke<DependencyReport>('check_dependencies')
    } catch {
      // ignore
    }
    try {
      await listen<DepProgressEvent>('deps-progress', (ev) => {
        state.depProgress = ev.payload
        render()
      })
      await listen<WarmupState>('warmup-progress', (ev) => {
        state.warmup = ev.payload
        render()
      })
      await listen<UpdateProgressEvent>('update-progress', (ev) => {
        state.updateProgress = ev.payload
        if (ev.payload.stage === 'error') {
          state.installingUpdate = false
        }
        render()
      })
    } catch {
      // ignore
    }
    await loadArtworkForLibrary()
    try {
      const win = getCurrentWebviewWindow()
      await win.onDragDropEvent(async (event) => {
        if (event.payload.type === 'drop' && event.payload.paths.length > 0) {
          try {
            await importGameFolder(event.payload.paths[0])
          } catch (err) {
            notify(`Folder scan error: ${String(err)}`)
          }
        }
      })
    } catch {
      // ignore if drag-drop listener unsupported in test env
    }
  } catch (err) {
    state.toast = `Backend init error: ${String(err)}`
  }
  render()
}

bootstrap()
