export interface ThemePreset {
  id: string
  name: string
  tagline: string
  scheme: 'dark' | 'light'
  tokens: {
    bg: string
    'bg-elevated': string
    surface: string
    'surface-hover': string
    border: string
    'border-strong': string
    fg: string
    'fg-muted': string
    'fg-subtle': string
    accent: string
    'accent-2': string
    'accent-fg': string
    ok: string
    warn: string
    danger: string
  }
}

export const THEME_PRESETS: ThemePreset[] = [
  {
    id: 'neon-tech',
    name: 'DarkVoid Neon Tech',
    tagline: 'Void obsidian, electric cyan & neon violet',
    scheme: 'dark',
    tokens: {
      bg: '#0b0d12',
      'bg-elevated': '#10131b',
      surface: '#151821',
      'surface-hover': '#1c202c',
      border: '#232838',
      'border-strong': '#333b52',
      fg: '#e2e8f0',
      'fg-muted': '#94a3b8',
      'fg-subtle': '#64748b',
      accent: '#38bdf8',
      'accent-2': '#a855f7',
      'accent-fg': '#04101a',
      ok: '#34d399',
      warn: '#fbbf24',
      danger: '#f87171',
    },
  },
  {
    id: 'obsidian',
    name: 'Obsidian',
    tagline: 'Deep matte monochrome',
    scheme: 'dark',
    tokens: {
      bg: '#0c0c0c',
      'bg-elevated': '#121212',
      surface: '#181818',
      'surface-hover': '#222222',
      border: '#262626',
      'border-strong': '#3e3e3e',
      fg: '#f2f2f2',
      'fg-muted': '#a3a3a3',
      'fg-subtle': '#6e6e6e',
      accent: '#f5f5f5',
      'accent-2': '#cbd5e1',
      'accent-fg': '#0c0c0c',
      ok: '#7fa68a',
      warn: '#bfa06c',
      danger: '#bf7575',
    },
  },
  {
    id: 'paper',
    name: 'Paper',
    tagline: 'Warm editorial white',
    scheme: 'light',
    tokens: {
      bg: '#f7f6f3',
      'bg-elevated': '#fdfdfc',
      surface: '#efede8',
      'surface-hover': '#e5e2db',
      border: '#dedbd4',
      'border-strong': '#b5b0a6',
      fg: '#141413',
      'fg-muted': '#52504c',
      'fg-subtle': '#827f78',
      accent: '#0284c7',
      'accent-2': '#7c3aed',
      'accent-fg': '#fdfdfc',
      ok: '#15803d',
      warn: '#a16207',
      danger: '#b91c1c',
    },
  },
  {
    id: 'vice',
    name: 'Vice',
    tagline: 'Midnight plum & sunset pink',
    scheme: 'dark',
    tokens: {
      bg: '#0b0714',
      'bg-elevated': '#140d21',
      surface: '#1d132e',
      'surface-hover': '#291c40',
      border: '#32224c',
      'border-strong': '#5a3880',
      fg: '#fff6fb',
      'fg-muted': '#c4b1d8',
      'fg-subtle': '#8771a1',
      accent: '#ff4d8d',
      'accent-2': '#a855f7',
      'accent-fg': '#160510',
      ok: '#2ee6c5',
      warn: '#ffb454',
      danger: '#ff5c6c',
    },
  },
  {
    id: 'ocean',
    name: 'Ocean',
    tagline: 'Deep navy & neon aqua',
    scheme: 'dark',
    tokens: {
      bg: '#06111a',
      'bg-elevated': '#0b1b29',
      surface: '#112638',
      'surface-hover': '#19354d',
      border: '#1f3f59',
      'border-strong': '#32688f',
      fg: '#eef9ff',
      'fg-muted': '#9dc3d8',
      'fg-subtle': '#6289a1',
      accent: '#18e0d0',
      'accent-2': '#38bdf8',
      'accent-fg': '#04151a',
      ok: '#3ef0a8',
      warn: '#ffc266',
      danger: '#ff667a',
    },
  },
  {
    id: 'leonida',
    name: 'Leonida',
    tagline: 'Tropical dusk & amber gold',
    scheme: 'dark',
    tokens: {
      bg: '#120a0d',
      'bg-elevated': '#1c1015',
      surface: '#28171e',
      'surface-hover': '#362029',
      border: '#472a36',
      'border-strong': '#754356',
      fg: '#fff5ee',
      'fg-muted': '#d1aeb9',
      'fg-subtle': '#966e7b',
      accent: '#ff9442',
      'accent-2': '#f43f5e',
      'accent-fg': '#1a0a04',
      ok: '#34e0b8',
      warn: '#ffd166',
      danger: '#ff4f79',
    },
  },
  {
    id: 'zinc',
    name: 'Zinc',
    tagline: 'Cool neutral slate',
    scheme: 'dark',
    tokens: {
      bg: '#18181b',
      'bg-elevated': '#1f1f23',
      surface: '#27272c',
      'surface-hover': '#313138',
      border: '#32323a',
      'border-strong': '#4d4d59',
      fg: '#f4f4f6',
      'fg-muted': '#a1a1aa',
      'fg-subtle': '#71717a',
      accent: '#60a5fa',
      'accent-2': '#818cf8',
      'accent-fg': '#0f172a',
      ok: '#7ea68d',
      warn: '#c2a46e',
      danger: '#c67d81',
    },
  },
  {
    id: 'chalk',
    name: 'Chalk',
    tagline: 'Crisp studio gray',
    scheme: 'light',
    tokens: {
      bg: '#e6e6e4',
      'bg-elevated': '#f0f0ee',
      surface: '#dcdcd9',
      'surface-hover': '#d0d0cc',
      border: '#c4c4c0',
      'border-strong': '#92928d',
      fg: '#171717',
      'fg-muted': '#4a4a48',
      'fg-subtle': '#72726f',
      accent: '#2563eb',
      'accent-2': '#6d28d9',
      'accent-fg': '#f5f5f3',
      ok: '#166534',
      warn: '#854d0e',
      danger: '#991b1b',
    },
  },
  {
    id: 'ink',
    name: 'Ink',
    tagline: 'Pure high-contrast B&W',
    scheme: 'dark',
    tokens: {
      bg: '#000000',
      'bg-elevated': '#080808',
      surface: '#111111',
      'surface-hover': '#1d1d1d',
      border: '#2c2c2c',
      'border-strong': '#686868',
      fg: '#ffffff',
      'fg-muted': '#c2c2c2',
      'fg-subtle': '#808080',
      accent: '#ffffff',
      'accent-2': '#a1a1aa',
      'accent-fg': '#000000',
      ok: '#34d399',
      warn: '#fbbf24',
      danger: '#f87171',
    },
  },
  {
    id: 'amber-dark',
    name: 'Volcanic Amber',
    tagline: 'Dark volcanic charcoal & copper',
    scheme: 'dark',
    tokens: {
      bg: '#0c0b0a',
      'bg-elevated': '#141210',
      surface: '#1c1917',
      'surface-hover': '#26221f',
      border: '#2a2522',
      'border-strong': '#433b35',
      fg: '#f5f2ee',
      'fg-muted': '#a89f96',
      'fg-subtle': '#736a62',
      accent: '#fb923c',
      'accent-2': '#f59e0b',
      'accent-fg': '#140900',
      ok: '#4ade80',
      warn: '#fbbf24',
      danger: '#f87171',
    },
  },
]

export const DEFAULT_THEME_ID = 'neon-tech'

export function getTheme(id: string): ThemePreset {
  return THEME_PRESETS.find((t) => t.id === id) ?? THEME_PRESETS[0]
}

export function applyTheme(id: string): ThemePreset {
  const theme = getTheme(id)
  const root = document.documentElement
  root.dataset.theme = theme.id
  root.style.colorScheme = theme.scheme
  for (const [key, value] of Object.entries(theme.tokens)) {
    root.style.setProperty(`--${key}`, value)
  }
  return theme
}
