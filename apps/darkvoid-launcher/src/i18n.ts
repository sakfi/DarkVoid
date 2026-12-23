export interface LocaleOption {
  code: string
  label: string
  rtl?: boolean
}

export const LOCALE_OPTIONS: LocaleOption[] = [
  { code: 'en', label: 'English' },
  { code: 'ar', label: 'العربية', rtl: true },
  { code: 'de', label: 'Deutsch' },
  { code: 'es', label: 'Español' },
  { code: 'fr', label: 'Français' },
  { code: 'it', label: 'Italiano' },
  { code: 'ja', label: '日本語' },
  { code: 'ko', label: '한국어' },
  { code: 'pl', label: 'Polski' },
  { code: 'pt-BR', label: 'Português (BR)' },
  { code: 'ru', label: 'Русский' },
  { code: 'tr', label: 'Türkçe' },
  { code: 'zh-CN', label: '简体中文' },
  { code: 'zh-TW', label: '繁體中文' },
]

const LOADERS: Record<string, () => Promise<{ default: Record<string, string> }>> = {
  ar: () => import('./locales/ar'),
  de: () => import('./locales/de'),
  es: () => import('./locales/es'),
  fr: () => import('./locales/fr'),
  it: () => import('./locales/it'),
  ja: () => import('./locales/ja'),
  ko: () => import('./locales/ko'),
  pl: () => import('./locales/pl'),
  'pt-BR': () => import('./locales/pt-BR'),
  ru: () => import('./locales/ru'),
  tr: () => import('./locales/tr'),
  'zh-CN': () => import('./locales/zh-CN'),
  'zh-TW': () => import('./locales/zh-TW'),
}

let activeLocale = 'en'
let activeDict: Record<string, string> = {}

export async function setLocale(code: string): Promise<string> {
  const safe = LOCALE_OPTIONS.some((l) => l.code === code) ? code : 'en'
  activeLocale = safe
  const opt = LOCALE_OPTIONS.find((l) => l.code === safe)
  document.documentElement.lang = safe
  document.documentElement.dir = opt?.rtl ? 'rtl' : 'ltr'
  if (safe === 'en') {
    activeDict = {}
    return safe
  }
  const loader = LOADERS[safe]
  if (!loader) {
    activeDict = {}
    return 'en'
  }
  try {
    const mod = await loader()
    activeDict = mod.default ?? {}
  } catch {
    activeDict = {}
  }
  return safe
}

export function getLocale(): string {
  return activeLocale
}

export function t(key: string): string {
  return activeDict[key] ?? key
}
