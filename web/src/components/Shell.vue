<script setup lang="ts">
import { computed, provide, ref, watch, watchEffect } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useElementSize, useEventListener } from '@vueuse/core';
import { CHORD_MS, keyAct, typingAt } from '../appKeys';
import { backToRow, walkRows } from '../listKeys';
import { toast } from '../act';
import { useWaitNotifications } from '../notify';
import { useOpenWait, waiting } from '../waits';
import { useAssistant, useNewChain, useWorkContext } from '../nav';
import { useTabProject } from '../focus';
import { catalog, projectOf, standingOf } from '../catalog';
import { opened } from '../openChain';
import { pageNamed } from '../pageHeading';
import { pageTitle } from '../pageTitle';
import { assistant } from '../assistant';
import { said } from '../banner';
import { ask } from '../replica';
import { session } from '../session';
import { DETAILS_MIN_WIDTH, listSidebar, singlePane, useNarrowViewport, useWorkspaceWidth, workspaceContext, workspaceNavigation, workspaceNavigator } from '../panels';
import AssistantPanel from './AssistantPanel.vue';
import CommandPalette from './CommandPalette.vue';
import KeysHelp from './KeysHelp.vue';
import TopBar from './TopBar.vue';
import WorkspaceNavigation from './WorkspaceNavigation.vue';
import HealthBar from './HealthBar.vue';
import ConnectionBanner from './ConnectionBanner.vue';
import NewChain from './NewChain.vue';
import EmptyState from './EmptyState.vue';
import PageBody from './PageBody.vue';
import Icon from './Icon.vue';
import Spinner from './Spinner.vue';
import { Button } from '@/components/ui/button';
import { Toaster } from '@/components/ui/sonner';
import WorkspaceResize from './WorkspaceResize.vue';
import { TooltipProvider } from '@/components/ui/tooltip';

// Until the first snapshot has been had and while no session is up, only what the connection is doing, centered: there is
// nothing yet to show. Once a replica is held, the signed-in app, whatever the link does (ADR-0094): when the link goes, the
// page stays as it was, read-only, and the connection banner says since when and how it reconnects; what would change
// something says why it cannot while the link is down, and a message still goes, once the link is back. The app: the top
// bar, the connection banner while what is shown may not be current, the health bar when agents
// cannot run, the routed view (the page's one main landmark, which a skip link at the very top moves focus to) once the first
// snapshot is in and a loading line until then, so no page draws the empty it would show for what it does not know yet; the Assistant beside the view or in place of it on a narrow screen (?assistant=1: a chat
// the owner keeps working beside, so it takes room from the view rather than covering it) at the width he dragged it to (panels.ts), the
// new-chain layer over them (?new=1) and the feedback lines at the bottom center. The badge counts what the server's
// board says needs the owner, and a screen reader is told when that count rises (a live region), as the tab's title and
// the Work badge show it.
const single = useNarrowViewport();
const toReview = computed(() => catalog.board?.needsYou ?? 0);
// A chain's page is named by the chain (its title, "Chain" until it is loaded); every other page by its tab, or its title. The name is the tab's
// title and the page's one h1, which no page draws itself (a header a page draws is a heading beneath it: pageHeading.ts).
provide(pageNamed, true);
provide(workspaceNavigation, true);
const route = useRoute();
// The project this tab is narrowed to: settled on the owner's focus, and moved when the Assistant moves it (focus.ts).
useTabProject();
const page = computed(() => {
  if (route.name === 'board' && route.query.list === '1') return 'All work';
  if (route.name !== 'chain') return route.meta.tab ?? route.meta.title;
  return opened.view?.chain.chain.id === route.params.id ? opened.view.chain.chain.title : 'Chain';
});
watchEffect(() => (document.title = pageTitle(toReview.value, page.value)));
const waits = ref('');
watch(toReview, (n, was) => (waits.value = n > was ? `${n} now need you` : ''));
const main = ref<HTMLElement>();
const { width: mainWidth } = useElementSize(main);
const assistantContent = ref<HTMLElement>();
const frame = ref<HTMLElement>();
const layout = ref<HTMLElement>();
const { width: navigatorRoom } = useElementSize(layout);
const workspace = ref<HTMLElement>();
const { width: workspaceWidth } = useElementSize(workspace);
const { open: creating, close: closeNew } = useNewChain();
const { open: assisting, show: showAssistant, toggle: toggleAssistant } = useAssistant();
const { compact: compactViewport, open: contextShown, toggle: toggleContext } = useWorkContext();
// The splitter resolves its pixel constraints when the second pane registers. The navigator's initial layout must be measured first.
const showsAssistant = computed(() => assisting.value && !!assistant.view && (compactViewport.value || workspaceWidth.value > DETAILS_MIN_WIDTH + workspaceContext.minSize));
const assistantOnly = computed(() => compactViewport.value && showsAssistant.value);
const navigatorOnly = computed(() => single.value && (route.query.nav === '1' || (route.name === 'chain' && route.query.list === '1')));
const navigatorVisible = computed(() => !single.value || navigatorOnly.value);
const navigatorCollapsed = computed(() => !single.value && route.query.nav === '0');
const desktopNavigator = computed(() => !single.value && !navigatorCollapsed.value);
const desktopAssistant = computed(() => showsAssistant.value && !assistantOnly.value);
const navigator = useWorkspaceWidth('navw', workspaceNavigator, navigatorRoom);
const assistantPane = useWorkspaceWidth('contextw', workspaceContext, workspaceWidth);
const { width: navigatorWidth, max: navigatorMax } = navigator;
const { width: assistantWidth, max: assistantMax } = assistantPane;
const workspaceColumns = computed(() => desktopNavigator.value
  ? `${navigatorWidth.value}px 1px minmax(0, 1fr)`
  : navigatorCollapsed.value ? '48px minmax(0, 1fr)' : 'minmax(0, 1fr)');
const viewColumns = computed(() => desktopAssistant.value ? `minmax(0, 1fr) 1px ${assistantWidth.value}px` : 'minmax(0, 1fr)');
const navigationLabel = computed(() => single.value ? 'Open workspace navigation' : undefined);
let navigationTrigger: HTMLElement | undefined;
const activePane = computed(() => navigatorOnly.value ? 'navigator' : assistantOnly.value ? 'assistant' : 'view');
watch([activePane, () => route.path], ([pane, path], [previousPane, previousPath]) => {
  if (pane === previousPane) return;
  requestAnimationFrame(() => {
    if (activePane.value !== pane) return;
    const focused = document.activeElement;
    if (focused && focused !== document.body && focused.getClientRects().length) return;
    const target = pane === 'navigator' ? '#workspace-navigation [data-pane-focus]'
      : previousPane === 'navigator' && path === previousPath ? '[data-navigation-toggle]' : 'h1[data-pane-focus]';
    const trigger = previousPane === 'navigator' && path === previousPath && navigationTrigger?.getClientRects().length ? navigationTrigger : undefined;
    (trigger ?? frame.value?.querySelector<HTMLElement>(target))?.focus({ preventScroll: true });
  });
}, { flush: 'post' });
provide(singlePane, computed(() => single.value
  || (mainWidth.value > 0 && mainWidth.value < DETAILS_MIN_WIDTH + listSidebar.minSize + 1)));
const breadcrumb = computed(() => {
  const area = route.meta.area ?? 'work';
  const chainProject = route.name === 'chain' ? projectOf(standingOf(String(route.params.id)).project)?.name : undefined;
  return [chainProject, area.charAt(0).toUpperCase() + area.slice(1)].filter(Boolean).join(' / ');
});
const offline = computed(() => session.link.phase === 'offline');
// Nothing to show: no session, and no snapshot had yet.
const blank = computed(() => offline.value && !catalog.loaded);
// A page of an older build than the server's is turned away until it loads the newer one: nothing dials again, so it waits on
// the owner's Reload, not a spinner (ADR-0081).
const reload = () => location.reload();

// The app's keys (appKeys.ts) and what they open: the palette (⌘K, or the top bar's Find), the list of keys (?), the next thing
// that needs the owner (n, the first of the server's list), the board and the Assistant (g b, g a), and the rows of the list
// the owner is in (j, k, Esc: listKeys.ts). And a browser notification
// for what newly needs him, once he has turned them on (notify.ts).
const router = useRouter();
const showNavigator = (event?: MouseEvent) => {
  navigationTrigger = event?.currentTarget instanceof HTMLElement ? event.currentTarget : undefined;
  void router.push({ query: { ...route.query, nav: '1' } });
};
const closeNavigator = () => void router.replace({ query: { ...route.query, nav: undefined, list: route.name === 'chain' ? undefined : route.query.list } });
const toggleNavigator = (event?: MouseEvent) => single.value ? showNavigator(event) : void router.replace({ query: { ...route.query, nav: navigatorCollapsed.value ? undefined : '0' } });
const onChain = computed(() => route.name === 'chain');
async function showAgent() {
  if (assisting.value) await router.replace({ query: { ...route.query, assistant: undefined, assistantCard: undefined, assistantPanel: undefined } });
  void router.push({ name: 'chain', params: { ...route.params, tab: 'live' }, query: { ...route.query, context: undefined, workview: undefined, card: route.query.card ?? 'chair' } });
}
const openWait = useOpenWait();
const finding = ref(false);
let findTrigger: HTMLElement | undefined;
function openFind(event?: MouseEvent) {
  const trigger = event?.currentTarget ?? document.activeElement;
  findTrigger = trigger instanceof HTMLElement ? trigger : undefined;
  finding.value = true;
}
function restoreFindFocus(event: Event) {
  if (!findTrigger?.getClientRects().length) return;
  event.preventDefault();
  findTrigger.focus({ preventScroll: true });
}
const listingKeys = ref(false);
let afterG = false;
let chord: ReturnType<typeof setTimeout> | undefined;
useEventListener(window, 'keydown', (e: KeyboardEvent) => {
  if (blank.value || e.defaultPrevented || e.isComposing) return;
  const { act, afterG: next } = keyAct(e, typingAt(e.target), afterG);
  afterG = next;
  clearTimeout(chord);
  if (afterG) chord = setTimeout(() => (afterG = false), CHORD_MS);
  if (!act) return;
  // Esc is the row's only when there is a row to go back to; else it stays whatever else on the page takes it for.
  if (act === 'back' && navigatorOnly.value) {
    closeNavigator();
    e.preventDefault();
    return;
  }
  if (act === 'back') return void (backToRow(document.activeElement) && e.preventDefault());
  if ((act === 'down' || act === 'up') && !walkRows(act === 'down' ? 1 : -1, document.activeElement)) return;
  e.preventDefault();
  if (act === 'down' || act === 'up') return;
  if (act === 'palette') {
    if (finding.value) finding.value = false;
    else openFind();
  }
  else if (act === 'keys') listingKeys.value = true;
  else if (act === 'board') void router.push({ name: 'board' });
  else if (act === 'assistant') showAssistant();
  else if (waiting.value[0]) openWait(waiting.value[0]);
  else toast('Nothing needs you');
});
useWaitNotifications();
</script>

<template>
  <TooltipProvider :delay-duration="300">
    <div v-if="blank" class="flex h-full flex-col items-center justify-center gap-3 px-6 text-[13px] text-mut" data-phase="offline">
      <!-- The countdown is seen, not heard: a screen reader is told once what the page waits for. -->
      <p role="status" class="sr-only">{{ session.banner?.announce }}</p>
      <p class="flex max-w-md items-center gap-2" aria-hidden="true"><Spinner v-if="session.banner?.action !== 'reload'" :size="12" />{{ session.banner && said(session.banner) }}</p>
      <Button v-if="session.banner?.action === 'reload'" size="sm" data-reload @click="reload"><Icon name="repeat" :size="12" /> Reload</Button>
      <Button v-else-if="session.banner?.action === 'tryNow'" size="sm" variant="outline" data-try-now @click="ask({ ask: 'connect' })"><Icon name="repeat" :size="12" /> Try now</Button>
    </div>
    <div v-else ref="frame" class="grid h-full grid-rows-[minmax(0,1fr)]">
      <!-- Out of sight until the keyboard reaches it; its target takes the focus without joining the tab order. -->
      <a href="#main" class="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:border focus:border-line focus:bg-panel focus:px-3 focus:py-1.5 focus:text-text" @click.prevent="navigatorOnly ? frame?.querySelector<HTMLElement>('[data-pane-focus]')?.focus() : assistantOnly ? assistantContent?.focus() : main?.focus()">Skip to content</a>
      <div ref="layout" class="grid min-h-0 min-w-0" :style="{ gridTemplateColumns: workspaceColumns }">
        <div v-show="navigatorVisible" id="workspace-list" class="flex min-h-0 min-w-0">
          <WorkspaceNavigation :narrow="single" :collapsed="navigatorCollapsed" @close="closeNavigator" @toggle="toggleNavigator" @find="openFind" />
        </div>
        <WorkspaceResize v-if="desktopNavigator" label="Resize workspace navigation" controls="workspace-list" side="left"
          :width="navigatorWidth" :min="workspaceNavigator.minSize" :max="navigatorMax" :initial="workspaceNavigator.defaultSize"
          @resize="navigator.resize" @preview="navigator.preview" />
        <div v-show="!navigatorOnly" id="workspace-view" class="flex min-h-0 min-w-0 flex-col">
          <TopBar :title="assistantOnly ? 'Assistant' : page ?? 'Remit'" :breadcrumb="breadcrumb" :navigation-label="navigationLabel" :assistant-in-pane-nav="single && onChain" @find="openFind" @navigation="toggleNavigator">
            <Button v-if="onChain && !single" variant="outline" size="sm" data-context-toggle :aria-pressed="contextShown" @click="toggleContext">Context</Button>
          </TopBar>
          <ConnectionBanner />
          <HealthBar />
          <div ref="workspace" class="grid min-h-0 min-w-0 flex-1" :style="{ gridTemplateColumns: viewColumns }">
            <main v-show="!assistantOnly" :id="assistantOnly ? undefined : 'main'" ref="main" tabindex="-1" class="flex min-h-0 min-w-0 flex-col outline-none" :aria-busy="catalog.loaded ? undefined : true">
              <RouterView v-if="catalog.loaded" />
              <PageBody v-else><EmptyState class="flex items-center gap-2"><Spinner :size="12" />Loading…</EmptyState></PageBody>
            </main>
            <WorkspaceResize v-if="desktopAssistant" label="Resize the Assistant" controls="shell-assistant" side="right"
              :width="assistantWidth" :min="workspaceContext.minSize" :max="assistantMax" :initial="workspaceContext.defaultSize"
              @resize="assistantPane.resize" @preview="assistantPane.preview" />
            <div v-if="showsAssistant" id="shell-assistant" class="flex min-h-0 min-w-0">
              <main v-if="assistantOnly" id="main" ref="assistantContent" tabindex="-1" class="flex min-w-0 flex-1" aria-label="Assistant"><AssistantPanel :view="assistant.view!" /></main>
              <AssistantPanel v-else :view="assistant.view!" />
            </div>
          </div>
          <nav v-if="single && onChain" class="flex shrink-0 items-center justify-around gap-1 border-t border-line bg-bg2 px-1" aria-label="Workspace panes">
            <Button variant="ghost" class="min-h-10 px-2" @click="showNavigator">Work</Button>
            <Button variant="ghost" class="min-h-10 px-2" :aria-pressed="!assistantOnly && route.query.context !== '1' && !!route.query.card && route.query.workview !== 'tab'" @click="showAgent">Agent</Button>
            <Button variant="ghost" class="min-h-10 px-2" data-context-toggle :aria-pressed="contextShown" @click="toggleContext">Context</Button>
            <Button variant="ghost" class="min-h-10 px-2" data-assistant-toggle :aria-pressed="assisting" @click="toggleAssistant">Assistant</Button>
          </nav>
        </div>
      </div>
    </div>
    <div role="status" class="sr-only">{{ waits }}</div>
    <NewChain v-if="creating && !offline && catalog.loaded" @close="closeNew()" />
    <CommandPalette v-if="!blank" v-model:open="finding" @close-auto-focus="restoreFindFocus" />
    <KeysHelp v-if="!blank" v-model:open="listingKeys" />
    <Toaster :duration="2800" position="bottom-center" />
  </TooltipProvider>
</template>
