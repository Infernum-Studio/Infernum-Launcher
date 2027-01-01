<script setup lang="ts">
import { computed, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { api, localized } from '@/api/tauri'
import { longDate } from '@/format'
import { renderMarkdown } from '@/markdown'
import { useErrorsStore } from '@/stores/errors'
import { useNewsStore } from '@/stores/news'

const news = useNewsStore()
const errors = useErrorsStore()
const { locale } = useI18n()

const items = computed(() =>
  news.items.map((n) => ({
    id: n.id,
    image: n.image,
    day: n.date,
    date: longDate(n.date, locale.value),
    title: localized(n.title, locale.value) ?? n.id,
    html: renderMarkdown(localized(n.body, locale.value) ?? ''),
  })),
)

watch(() => news.items, news.markSeen, { immediate: true })

function openLink(e: Event) {
  const url = (e.target as Element).closest<HTMLElement>('[data-url]')?.dataset.url
  if (url && news.eventId) api.openNewsLink(news.eventId, url).catch(errors.report)
}
</script>

<template>
  <section class="glass-strong flex max-h-[min(560px,calc(100vh-14rem))] flex-col rounded-2xl" :aria-label="$t('home.news')">
    <h2 class="px-6 pt-6 pb-3 font-display text-2xl font-bold uppercase">{{ $t('home.news') }}</h2>
    <p v-if="!items.length" class="px-6 pb-6 text-sm text-muted">{{ $t(news.failed ? 'home.newsFailed' : 'home.noNews') }}</p>
    <div v-else class="min-h-0 divide-y divide-white/8 overflow-y-auto px-6 pb-3" tabindex="0" @click="openLink" @keydown.enter="openLink">
      <article v-for="n in items" :key="n.id" class="py-5 first:pt-1">
        <h3 class="text-lg leading-snug font-semibold text-balance">{{ n.title }}</h3>
        <time :datetime="n.day" class="mt-0.5 block text-xs text-faint">{{ n.date }}</time>
        <img v-if="n.image" :src="n.image" alt="" loading="lazy" class="mt-3 aspect-[5/2] w-full rounded-xl bg-white/5 object-cover" />
        <!-- eslint-disable-next-line vue/no-v-html -->
        <div v-if="n.html" class="body mt-3 text-sm leading-relaxed" v-html="n.html" />
      </article>
    </div>
  </section>
</template>

<style scoped>
.body {
  color: rgb(246 238 235 / 0.78);
  overflow-wrap: anywhere;
}
.body :deep(> * + *) {
  margin-top: 0.7em;
}
.body :deep(:is(h1, h2, h3, h4, h5, h6)) {
  font-weight: 600;
  color: var(--color-text);
}
.body :deep(strong) {
  color: var(--color-text);
}
.body :deep(ul) {
  list-style: disc;
  padding-left: 1.25em;
}
.body :deep(ol) {
  list-style: decimal;
  padding-left: 1.5em;
}
.body :deep(a) {
  color: var(--color-ember-soft);
  text-decoration: underline;
  text-underline-offset: 2px;
  cursor: pointer;
}
.body :deep(a:hover) {
  color: var(--color-ember);
}
.body :deep(blockquote) {
  padding-left: 0.9em;
  border-left: 1px solid rgb(255 255 255 / 0.2);
}
.body :deep(:is(code, pre)) {
  font-size: 0.92em;
  border-radius: 4px;
  background: rgb(0 0 0 / 0.3);
}
.body :deep(code) {
  padding: 0.1em 0.3em;
}
.body :deep(pre) {
  padding: 0.7em;
  overflow-x: auto;
}
.body :deep(pre code) {
  padding: 0;
  background: none;
}
.body :deep(:is(th, td)) {
  padding: 0.25em 0.8em 0.25em 0;
  text-align: left;
}
</style>
