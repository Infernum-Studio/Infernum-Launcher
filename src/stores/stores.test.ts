import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { nextTick } from 'vue'

type Handler = (payload: unknown) => void

const mocks = vi.hoisted(() => {
  const handlers: Record<string, Handler> = {}
  const listen = (name: string) => async (cb: Handler) => {
    handlers[name] = cb
    return () => {}
  }
  return {
    handlers,
    api: {
      play: vi.fn(),
      killGame: vi.fn(),
      cancelInstall: vi.fn(),
      gameStatus: vi.fn(),
      accountSkin: vi.fn(),
      eventsList: vi.fn(),
      newsList: vi.fn(),
      playtimeList: vi.fn(),
      discordLogin: vi.fn(),
      discordLogout: vi.fn(),
      discordSession: vi.fn(),
      discordCancelLogin: vi.fn(),
    },
    listenTo: {
      events: listen('events'),
      playtime: listen('playtime'),
      progress: listen('progress'),
      started: listen('started'),
      exited: listen('exited'),
      crashed: listen('crashed'),
      quarantined: listen('quarantined'),
    },
  }
})

vi.mock('@/api/tauri', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/tauri')>()),
  api: mocks.api,
  listenTo: mocks.listenTo,
}))

const { useLaunchStore } = await import('./launch')
const { useErrorsStore } = await import('./errors')
const { useEventsStore } = await import('./events')
const { useNewsStore } = await import('./news')
const { usePlaytimeStore } = await import('./playtime')
const { playedTime } = await import('@/format')
const { useSkinStore } = await import('./skin')
const { useDiscordStore } = await import('./discord')

beforeEach(() => {
  setActivePinia(createPinia())
  vi.clearAllMocks()
  mocks.api.gameStatus.mockResolvedValue({ runningEvent: null })
})

const event = (id: string, status: string) => ({ id, status, name: {}, art: {}, discord: {} })

describe('events store', () => {
  async function loaded(list: ReturnType<typeof event>[]) {
    mocks.api.eventsList.mockResolvedValue({ events: list, offline: false })
    const events = useEventsStore()
    await events.load()
    return events
  }

  it('opens the live event first, then testing, then any other', async () => {
    let events = await loaded([event('a', 'ended'), event('b', 'testing'), event('c', 'live')])
    expect(events.selected?.id).toBe('c')
    setActivePinia(createPinia())
    events = await loaded([event('a', 'ended'), event('b', 'testing')])
    expect(events.selected?.id).toBe('b')
    setActivePinia(createPinia())
    events = await loaded([event('a', 'ended')])
    expect(events.selected?.id).toBe('a')
    setActivePinia(createPinia())
    events = await loaded([])
    expect(events.selected).toBeNull()
  })

  it('keeps the chosen event until the launcher restarts', async () => {
    let events = await loaded([event('b', 'testing'), event('c', 'live')])
    events.select('b')
    expect(events.selected?.id).toBe('b')
    events.select('gone')
    expect(events.selected?.id).toBe('c')
    setActivePinia(createPinia())
    events = await loaded([event('b', 'testing'), event('c', 'live')])
    expect(events.selected?.id).toBe('c')
  })
})

describe('live updates', () => {
  const list = (events: unknown[], offline = false) => ({ events, offline })

  it('a refresh replaces the events without a restart', async () => {
    const events = useEventsStore()
    mocks.api.eventsList.mockRejectedValue({ code: 'network', message: 'x' })
    await events.load()
    expect(events.error?.code).toBe('network')

    mocks.api.eventsList.mockResolvedValue(list([event('a', 'testing')]))
    await events.refresh()
    expect(events.error).toBeNull()
    mocks.api.eventsList.mockResolvedValue(list([event('a', 'live')]))
    await events.refresh()
    expect(events.selected?.status).toBe('live')

    mocks.api.eventsList.mockRejectedValue({ code: 'network', message: 'x' })
    await events.refresh()
    expect(events.selected?.id).toBe('a')
  })

  it('takes the changes found by the backend', async () => {
    vi.stubGlobal('document', { hidden: false, addEventListener: vi.fn() })
    const events = useEventsStore()
    await events.keepFresh()
    mocks.handlers.events!(list([event('a', 'live')], true))
    expect(events.selected?.id).toBe('a')
    expect(events.offline).toBe(true)
    vi.unstubAllGlobals()
  })
})

describe('playtime', () => {
  it('starts with the saved minutes and follows the game', async () => {
    mocks.api.playtimeList.mockResolvedValue({ hc: 1 })
    const playtime = usePlaytimeStore()
    await playtime.load()
    expect(playtime.minutes).toEqual({ hc: 1 })
    mocks.handlers.playtime!({ hc: 2 })
    expect(playtime.minutes).toEqual({ hc: 2 })
  })

  it('formats hours and minutes', () => {
    expect([1, 59, 60, 125].map(playedTime)).toEqual(['1 min', '59 min', '1 h', '2 h 5 min'])
  })
})

describe('news store', () => {
  const saved = new Map<string, string>()
  const withNews = (id: string, newsSha512?: string) =>
    ({ ...event(id, 'live'), packVersion: '1', newsSha512 }) as Parameters<ReturnType<typeof useNewsStore>['sync']>[0]
  const item = (id: string) => ({ id, date: '2026-12-22', title: { es: id }, body: {} })

  beforeEach(() => {
    saved.clear()
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => saved.get(k) ?? null,
      setItem: (k: string, v: string) => saved.set(k, v),
    })
  })

  it('reloads only when the published news change', async () => {
    const news = useNewsStore()
    mocks.api.newsList.mockResolvedValueOnce([item('a')])
    await news.sync(withNews('hc', 'v1'))
    await news.sync(withNews('hc', 'v1'))
    expect(mocks.api.newsList).toHaveBeenCalledTimes(1)
    mocks.api.newsList.mockResolvedValueOnce([])
    await news.sync(withNews('hc', undefined))
    expect(news.items).toEqual([])
  })

  it('keeps what it has when a download fails, and retries', async () => {
    const news = useNewsStore()
    mocks.api.newsList.mockResolvedValueOnce([item('a')])
    await news.sync(withNews('hc', 'v1'))
    mocks.api.newsList.mockRejectedValueOnce({ code: 'network', message: 'x' })
    await news.sync(withNews('hc', 'v2'))
    expect(news.failed).toBe(true)
    expect(news.items).toHaveLength(1)
    mocks.api.newsList.mockResolvedValueOnce([item('b'), item('a')])
    await news.sync(withNews('hc', 'v2'))
    expect(news.failed).toBe(false)
    expect(news.items).toHaveLength(2)
  })

  it('drops an answer for an event that is no longer open', async () => {
    const news = useNewsStore()
    let finish!: (v: unknown) => void
    mocks.api.newsList.mockReturnValueOnce(new Promise((r) => (finish = r))).mockResolvedValue([item('b')])
    const first = news.sync(withNews('one', 'v1'))
    await news.sync(withNews('two', 'v1'))
    finish([item('a')])
    await first
    expect(news.items.map((n) => n.id)).toEqual(['b'])
  })

  it('marks new items as unread, but not edited ones', async () => {
    mocks.api.newsList.mockResolvedValue([item('a')])
    let news = useNewsStore()
    await news.sync(withNews('hc', 'v1'))
    expect(news.unread).toBe(true)
    news.markSeen()
    expect(news.unread).toBe(false)

    setActivePinia(createPinia())
    news = useNewsStore()
    await news.sync(withNews('hc', 'v2'))
    expect(news.unread).toBe(false)
    mocks.api.newsList.mockResolvedValue([item('b'), item('a')])
    await news.sync(withNews('hc', 'v3'))
    expect(news.unread).toBe(true)
  })
})

describe('launch store', () => {
  it('follows backend events through a launch', async () => {
    const launch = useLaunchStore()
    await launch.listenAll()
    mocks.handlers.progress!({ eventId: 'e', step: 'mods', percent: 40, message: null })
    expect(launch.phase).toBe('installing')
    expect(launch.percent).toBe(40)
    mocks.handlers.started!({ eventId: 'e', processId: 'p' })
    expect(launch.phase).toBe('running')
    mocks.handlers.progress!({ eventId: 'e', step: 'launching', percent: null, message: null })
    expect(launch.phase).toBe('running')
    mocks.handlers.exited!({ eventId: 'e', code: 0, crashed: false })
    expect(launch.phase).toBe('idle')
  })

  it('stays cancelling when a late download update arrives', async () => {
    const launch = useLaunchStore()
    await launch.listenAll()
    mocks.handlers.progress!({ eventId: 'e', step: 'mods', percent: 40, message: null })
    await launch.stop()
    mocks.handlers.progress!({ eventId: 'e', step: 'mods', percent: 45, message: null })
    expect(launch.phase).toBe('cancelling')
    expect(launch.percent).toBeNull()
  })

  it('picks up a game that is already running', async () => {
    mocks.api.gameStatus.mockResolvedValue({ runningEvent: 'e' })
    const launch = useLaunchStore()
    await launch.listenAll()
    expect(launch.phase).toBe('running')
    expect(launch.eventId).toBe('e')
  })

  it('shows failures but not the user cancelling', async () => {
    const launch = useLaunchStore()
    mocks.api.play.mockRejectedValueOnce({ code: 'cancelled', message: 'x' })
    await launch.play('e')
    expect(launch.error).toBeNull()
    expect(launch.phase).toBe('idle')

    mocks.api.play.mockRejectedValueOnce({ code: 'network', message: 'x' })
    await launch.play('e')
    expect(launch.error?.code).toBe('network')
    expect(launch.phase).toBe('idle')
  })

  it('asks for a Discord login instead of showing an error', async () => {
    const launch = useLaunchStore()
    mocks.api.play.mockRejectedValueOnce({ code: 'login_required', message: 'x' })
    await launch.play('hc')
    expect(launch.error).toBeNull()
    expect(launch.needsDiscord).toEqual({ eventId: 'hc', expired: false })
    expect(launch.phase).toBe('idle')
  })

  it('a login started anywhere opens the event that asked for it, once', async () => {
    const discord = useDiscordStore()
    const launch = useLaunchStore()
    let finish!: (v: unknown) => void
    mocks.api.discordLogin.mockReturnValueOnce(new Promise((r) => (finish = r)))
    const login = discord.login()
    mocks.api.play.mockRejectedValueOnce({ code: 'login_required', message: 'x' }).mockResolvedValue(undefined)
    await launch.play('hc')
    expect(launch.needsDiscord?.eventId).toBe('hc')

    const session = { user: { id: '1', name: 'tester' }, expiresAt: '2026-11-01T00:00:00Z' }
    finish({ status: 'loggedIn', session })
    await login
    await nextTick()
    expect(launch.needsDiscord).toBeNull()
    expect(mocks.api.play.mock.calls).toEqual([['hc'], ['hc']])
  })

  it('logging in after closing the dialog does not start the game', async () => {
    const discord = useDiscordStore()
    const launch = useLaunchStore()
    mocks.api.play.mockRejectedValueOnce({ code: 'login_required', message: 'x' })
    await launch.play('hc')
    launch.needsDiscord = null
    discord.session = { user: { id: '1', name: 'tester' }, expiresAt: '2026-11-01T00:00:00Z' }
    await nextTick()
    expect(mocks.api.play).toHaveBeenCalledOnce()
  })

  it('a session the API rejects stops showing as logged in', async () => {
    const discord = useDiscordStore()
    discord.session = { user: { id: '1', name: 'tester' }, expiresAt: '2026-11-01T00:00:00Z' }
    const launch = useLaunchStore()
    mocks.api.play.mockRejectedValueOnce({ code: 'login_required', message: 'x' })
    await launch.play('hc')
    expect(launch.needsDiscord).toEqual({ eventId: 'hc', expired: true })
    expect(discord.session).toBeNull()
  })

  it('stop kills a running game and cancels an install', async () => {
    const launch = useLaunchStore()
    launch.phase = 'installing'
    await launch.stop()
    expect(mocks.api.cancelInstall).toHaveBeenCalledOnce()
    launch.phase = 'running'
    await launch.stop()
    expect(mocks.api.killGame).toHaveBeenCalledOnce()
  })
})

describe('errors store', () => {
  it('keeps the latest error and ignores cancels', () => {
    const errors = useErrorsStore()
    errors.report({ code: 'cancelled', message: 'x' })
    expect(errors.current).toBeNull()
    errors.report({ code: 'io', message: 'disk' })
    expect(errors.current?.code).toBe('io')
    errors.report('boom')
    expect(errors.current).toEqual({ code: 'internal', message: 'boom' })
    errors.clear()
    expect(errors.current).toBeNull()
  })
})

describe('skin store', () => {
  it('fetches each skin once and retries failures', async () => {
    const skins = useSkinStore()
    mocks.api.accountSkin.mockResolvedValue({ dataUrl: 'data:a', slim: false })
    await Promise.all([skins.fetchSkin('a'), skins.fetchSkin('a')])
    await skins.fetchSkin('a')
    expect(mocks.api.accountSkin).toHaveBeenCalledTimes(1)

    mocks.api.accountSkin.mockRejectedValueOnce({ code: 'network', message: 'x' })
    await expect(skins.fetchSkin('b')).rejects.toMatchObject({ code: 'network' })
    await expect(skins.fetchSkin('b')).resolves.toMatchObject({ dataUrl: 'data:a' })
    expect(mocks.api.accountSkin).toHaveBeenCalledTimes(3)
  })
})

describe('discord store', () => {
  const session = { user: { id: '1', name: 'tester' }, expiresAt: '2026-11-01T00:00:00Z' }

  it('keeps the session after logging in and drops it on logout', async () => {
    const discord = useDiscordStore()
    mocks.api.discordLogin.mockResolvedValueOnce({ status: 'loggedIn', session })
    await discord.login()
    expect(discord.session?.user.name).toBe('tester')
    expect(discord.waiting).toBe(false)

    await discord.logout()
    expect(discord.session).toBeNull()
  })

  it('loads the saved session, or none', async () => {
    const discord = useDiscordStore()
    expect(discord.loaded).toBe(false)
    mocks.api.discordSession.mockResolvedValueOnce(session)
    await discord.load()
    expect(discord.loaded).toBe(true)
    expect(discord.session?.user.id).toBe('1')
    mocks.api.discordSession.mockResolvedValueOnce(null)
    await discord.load()
    expect(discord.session).toBeNull()
  })

  it('counts as loaded even if reading the session fails', async () => {
    const discord = useDiscordStore()
    mocks.api.discordSession.mockRejectedValueOnce({ code: 'io', message: 'x' })
    await expect(discord.load()).rejects.toMatchObject({ code: 'io' })
    expect(discord.loaded).toBe(true)
    expect(discord.session).toBeNull()
  })

  it('denied, timed out and cancelled logins leave no session', async () => {
    const discord = useDiscordStore()
    const problems = { denied: 'accounts.discordDenied', timedOut: 'accounts.discordTimedOut', cancelled: null }
    for (const [status, problem] of Object.entries(problems)) {
      mocks.api.discordLogin.mockResolvedValueOnce({ status })
      await discord.login()
      expect(discord.problem).toBe(problem)
      expect(discord.session).toBeNull()
      expect(discord.waiting).toBe(false)
    }
  })

  it('a failed login stops waiting and reports the error', async () => {
    const discord = useDiscordStore()
    mocks.api.discordLogin.mockRejectedValueOnce({ code: 'api_unavailable', message: 'x' })
    await discord.login()
    expect(discord.problem).toBe('errors.api_unavailable')
    expect(discord.waiting).toBe(false)
    expect(discord.session).toBeNull()
  })

  it('cancel asks the backend to stop the login', async () => {
    const discord = useDiscordStore()
    mocks.api.discordCancelLogin.mockResolvedValueOnce(undefined)
    await discord.cancel()
    expect(mocks.api.discordCancelLogin).toHaveBeenCalledOnce()
  })

  it('keeps the session if logging out fails', async () => {
    const discord = useDiscordStore()
    discord.session = session
    mocks.api.discordLogout.mockRejectedValueOnce({ code: 'io', message: 'x' })
    await expect(discord.logout()).rejects.toMatchObject({ code: 'io' })
    expect(discord.session).toEqual(session)
  })

  it('a replaced login does not stop the new one from waiting', async () => {
    const discord = useDiscordStore()
    let finishFirst!: (v: unknown) => void
    mocks.api.discordLogin
      .mockReturnValueOnce(new Promise((r) => (finishFirst = r)))
      .mockReturnValueOnce(new Promise(() => {}))
    const first = discord.login()
    void discord.login()
    finishFirst({ status: 'denied' })
    await first
    expect(discord.waiting).toBe(true)
    expect(discord.problem).toBeNull()
    expect(discord.session).toBeNull()
  })
})
