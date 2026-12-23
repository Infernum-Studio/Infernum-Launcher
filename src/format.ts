export function longDate(date: string, locale: string): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: 'long', timeZone: 'UTC' }).format(new Date(date))
}

export function gb(mb: number): string {
  return (Math.round((mb / 1024) * 10) / 10).toFixed(1)
}

export function playedTime(minutes: number): string {
  const h = Math.floor(minutes / 60)
  const min = minutes % 60
  return [h && `${h} h`, min && `${min} min`].filter(Boolean).join(' ')
}
