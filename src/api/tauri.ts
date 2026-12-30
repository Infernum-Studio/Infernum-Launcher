import { Channel, invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export interface AppError {
  code: string
  message: string
  details?: unknown
}

export function toAppError(err: unknown): AppError {
  if (err && typeof err === 'object' && 'code' in err && 'message' in err) {
    return err as AppError
  }
  return { code: 'internal', message: String(err) }
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(cmd, args)
  } catch (err) {
    throw toAppError(err)
  }
}

export type Language = 'es'

export interface Account {
  id: string
  name: string
  kind: 'offline' | 'microsoft'
}

export interface Settings {
  schemaVersion: number
  onboardingDone: boolean
  language: Language
  ramMb: number
  jvmArgs: string
  discordRpc: boolean
  closeOnLaunch: boolean
  logReports: boolean
  newsNotifications: boolean
  activeAccount: string | null
  accounts: Account[]
}

export type SettingsPatch = Partial<
  Pick<
    Settings,
    | 'onboardingDone'
    | 'language'
    | 'ramMb'
    | 'jvmArgs'
    | 'discordRpc'
    | 'closeOnLaunch'
    | 'logReports'
    | 'newsNotifications'
  >
>

export interface SystemInfo {
  totalRamMb: number
  maxRamMb: number
  minRamMb: number
  os: string
  version: string
  msaEnabled: boolean
}

export type Localized = Partial<Record<Language, string>>
export type EventStatus = 'testing' | 'live' | 'ended'

export interface InfernumEvent {
  id: string
  name: Localized
  status: EventStatus
  packVersion: string
  ram?: { minMb: number; recommendedMb: number } | null
  startsAt?: string | null
  newsSha512?: string | null
  art: { background?: string | null; logo?: string | null; accent?: string | null }
}

export interface NewsItem {
  id: string
  date: string
  title: Localized
  body: Localized
  image?: string | null
}

export function localized(text: Localized, lang: string): string | null {
  return text[lang as Language] ?? text.es ?? Object.values(text)[0] ?? null
}

export function eventName(e: InfernumEvent, lang: string): string | null {
  return localized(e.name, lang)
}

export type Playtime = Record<string, Record<string, number>>

export interface EventsList {
  events: InfernumEvent[]
  offline: boolean
}

export interface AccountsList {
  accounts: Account[]
  active: string | null
}

export interface DiscordSession {
  user: { id: string; name: string }
  expiresAt: string
}

export type DiscordLoginOutcome =
  | { status: 'loggedIn'; session: DiscordSession }
  | { status: 'cancelled' | 'denied' | 'timedOut' | 'replaced' }

export type UpdateStatus =
  | { state: 'checking' }
  | { state: 'downloading'; version: string; percent: number }
  | { state: 'installing' | 'manual'; version: string }

export type FolderKind = 'instances' | 'logs' | 'screenshots' | 'quarantine' | 'launcherLogs'

export const api = {
  settingsGet: () => call<Settings>('settings_get'),
  settingsSet: (patch: SettingsPatch) => call<Settings>('settings_set', { patch }),
  systemInfo: () => call<SystemInfo>('system_info'),
  eventsList: (refresh: boolean) => call<EventsList>('events_list', { refresh }),
  newsList: (eventId: string) => call<NewsItem[]>('news_list', { eventId }),
  openNewsLink: (eventId: string, url: string) => call<void>('open_news_link', { eventId, url }),
  accountsList: () => call<AccountsList>('accounts_list'),
  accountsAddOffline: (name: string) => call<AccountsList>('accounts_add_offline', { name }),
  accountsRemove: (id: string) => call<AccountsList>('accounts_remove', { id }),
  accountsSetActive: (id: string) => call<AccountsList>('accounts_set_active', { id }),
  accountsLoginMicrosoft: () => call<AccountsList | null>('accounts_login_microsoft'),
  accountSkin: (id: string) => call<{ dataUrl: string; slim: boolean }>('account_skin', { id }),
  openLink: (link: 'discord' | 'twitter' | 'downloads') => call<void>('open_link', { link }),
  discordSession: () => call<DiscordSession | null>('discord_session'),
  discordLogin: () => call<DiscordLoginOutcome>('discord_login'),
  discordCancelLogin: () => call<void>('discord_cancel_login'),
  discordLogout: () => call<void>('discord_logout'),
  play: (eventId: string) => call<void>('play', { eventId }),
  cancelInstall: () => call<void>('cancel_install'),
  killGame: () => call<void>('kill_game'),
  gameStatus: () => call<{ runningEvent: string | null }>('game_status'),
  playtimeList: () => call<Playtime>('playtime_list'),
  openFolder: (kind: FolderKind, eventId?: string) => call<void>('open_folder', { kind, eventId }),
  updateCheck: () => call<{ version: string; manual: boolean } | null>('update_check'),
  updateRestart: () => call<void>('update_restart'),
  updateRun: (onStatus: (status: UpdateStatus) => void) =>
    call<void>('update_run', { onStatus: new Channel<UpdateStatus>(onStatus) }),
}


export type ProgressStep =
  | 'checking'
  | 'java'
  | 'pack'
  | 'minecraft'
  | 'loader'
  | 'mods'
  | 'privateMods'
  | 'integrity'
  | 'launching'
  | 'cancelling'

export interface ProgressPayload {
  eventId: string
  step: ProgressStep
  percent: number | null
  message: string | null
}

export interface QuarantinedPayload {
  eventId: string
  folder: string
  files: { name: string; size: number }[]
}

export const listenTo = {
  events: (cb: (list: EventsList) => void) => listen<EventsList>('events://updated', (e) => cb(e.payload)),
  outdated: (cb: (error: AppError) => void) => listen<AppError>('events://outdated', (e) => cb(e.payload)),
  playtime: (cb: (minutes: Playtime) => void) =>
    listen<Playtime>('playtime://updated', (e) => cb(e.payload)),
  progress: (cb: (p: ProgressPayload) => void): Promise<UnlistenFn> =>
    listen<ProgressPayload>('launch://progress', (e) => cb(e.payload)),
  started: (cb: (p: { eventId: string; processId: string }) => void) =>
    listen<{ eventId: string; processId: string }>('launch://started', (e) => cb(e.payload)),
  exited: (cb: (p: { eventId: string; code: number | null; crashed: boolean }) => void) =>
    listen<{ eventId: string; code: number | null; crashed: boolean }>('launch://exited', (e) =>
      cb(e.payload),
    ),
  crashed: (cb: (p: { eventId: string; logPath: string }) => void) =>
    listen<{ eventId: string; logPath: string }>('launch://crashed', (e) => cb(e.payload)),
  quarantined: (cb: (p: QuarantinedPayload) => void) =>
    listen<QuarantinedPayload>('integrity://quarantined', (e) => cb(e.payload)),
}
