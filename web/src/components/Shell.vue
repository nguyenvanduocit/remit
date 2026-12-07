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
import { assistantColumn, DETAILS_MIN_WIDTH, listSidebar, singlePane, useNarrowViewport, workspaceNavigation } from '../panels';
import AssistantPanel from './AssistantPanel.vue';
import CommandPalette from './CommandPalette.vue';
import KeysHelp from './KeysHelp.vue';
import TopBar from './TopBar.vue';
import WorkspaceNavigation from './WorkspaceNavigation.vue';
import WorkspaceRail from './WorkspaceRail.vue';
import HealthBar from './HealthBar.vue';
import ConnectionBanner from './ConnectionBanner.vue';
import NewChain from './NewChain.vue';
import EmptyState from './EmptyState.vue';
import PageBody from './PageBody.vue';
import Icon from './Icon.vue';
import Spinner from './Spinner.vue';
import { Button } from '@/components/ui/button';
import { Toaster } from '@/components/ui/sonner';
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable';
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
const workspace = ref<HTMLElement>();
const { width: workspaceWidth } = useElementSize(workspace);
const { open: creating, close: closeNew } = useNewChain();
const { open: assisting, show: showAssistant, toggle: toggleAssistant } = useAssistant();
const { compact: compactViewport, open: contextShown, toggle: toggleContext } = useWorkContext();
const assistantPane = { ...assistantColumn, defaultSize: 286, minSize: 280, maxSize: 360 };
// The splitter resolves its pixel constraints when the second pane registers. The navigator's initial layout must be measured first.
const showsAssistant = computed(() => assisting.value && !!assistant.view && (compactViewport.value || workspaceWidth.value > DETAILS_MIN_WIDTH + assistantPane.minSize));
const assistantOnly = computed(() => compactViewport.value && showsAssistant.value);
const navigatorOnly = computed(() => single.value && (route.query.nav === '1' || (route.name === 'chain' && route.query.list === '1')));
const navigatorVisible = computed(() => single.value ? navigatorOnly.value : !compactViewport.value || route.query.nav !== '0');
const navigationLabel = computed(() => single.value ? 'Open workspace navigation' : compactViewport.value ? `${navigatorVisible.value ? 'Hide' : 'Show'} workspace navigation` : undefined);
const activePane = computed(() => navigatorOnly.value ? 'navigator' : assistantOnly.value ? 'assistant' : 'view');
watch(activePane, (pane) => {
  requestAnimationFrame(() => {
    if (activePane.value !== pane) return;
    const focused = document.activeElement;
    if (focused && focused !== document.body && focused.getClientRects().length) return;
    const target = pane === 'navigator' ? '#workspace-navigation [data-pane-focus]' : 'h1[data-pane-focus]';
    frame.value?.querySelector<HTMLElement>(target)?.focus({ preventScroll: true });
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
const showNavigator = () => void router.push({ query: { ...route.query, nav: '1' } });
const closeNavigator = () => void router.replace({ query: { ...route.query, nav: undefined, list: route.name === 'chain' ? undefined : route.query.list } });
const toggleNavigator = () => single.value ? showNavigator() : void router.replace({ query: { ...route.query, nav: navigatorVisible.value ? '0' : undefined } });
const onChain = computed(() => route.name === 'chain');
async function showAgent() {
  if (assisting.value) await router.replace({ query: { ...route.query, assistant: undefined, assistantCard: undefined, assistantPanel: undefined } });
  void router.push({ name: 'chain', params: { ...route.params, tab: 'live' }, query: { ...route.query, context: undefined, workview: undefined, card: route.query.card ?? 'chair' } });
}
const openWait = useOpenWait();
const finding = ref(false);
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
  if (act === 'palette') finding.value = !finding.value;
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
    <div v-else ref="frame" class="workspace-grid h-full">
      <!-- Out of sight until the keyboard reaches it; its target takes the focus without joining the tab order. -->
      <a href="#main" class="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:left-2 focus:z-50 focus:rounded-md focus:border focus:border-line focus:bg-panel focus:px-3 focus:py-1.5 focus:text-text" @click.prevent="navigatorOnly ? frame?.querySelector<HTMLElement>('[data-pane-focus]')?.focus() : assistantOnly ? assistantContent?.focus() : main?.focus()">Skip to content</a>
      <WorkspaceRail v-if="!single" />
      <ResizablePanelGroup class="workspace-main min-h-0 min-w-0" direction="horizontal">
        <ResizablePanel v-show="navigatorVisible" id="workspace-list" :order="1" class="flex" :class="{ 'basis-full!': navigatorOnly }" size-unit="px" :default-size="compactViewport ? 212 : 236" :min-size="196" :max-size="320">
          <WorkspaceNavigation :narrow="single" @close="closeNavigator" />
        </ResizablePanel>
        <ResizableHandle v-if="navigatorVisible && !single" aria-label="Resize workspace navigation" />
        <ResizablePanel v-show="!navigatorOnly" id="workspace-view" :order="2" class="flex min-h-0 min-w-0 flex-col" :class="{ 'basis-full!': !navigatorVisible }" size-unit="px" :min-size="single ? 0 : DETAILS_MIN_WIDTH">
          <TopBar :title="assistantOnly ? 'Assistant' : page ?? 'Remit'" :breadcrumb="breadcrumb" :navigation-label="navigationLabel" :assistant-in-pane-nav="single && onChain" @find="finding = true" @navigation="toggleNavigator">
            <Button v-if="onChain && !single" variant="outline" size="sm" data-context-toggle :aria-pressed="contextShown" @click="toggleContext">Context</Button>
          </TopBar>
          <ConnectionBanner />
          <HealthBar />
          <div ref="workspace" class="flex min-h-0 min-w-0 flex-1">
            <ResizablePanelGroup direction="horizontal" :auto-save-id="compactViewport ? undefined : 'shell'" class="min-h-0 flex-1">
              <ResizablePanel v-show="!assistantOnly" id="shell-view" :order="1" class="flex" size-unit="px" :min-size="single ? 0 : DETAILS_MIN_WIDTH">
                <main :id="assistantOnly ? undefined : 'main'" ref="main" tabindex="-1" class="flex min-h-0 min-w-0 flex-1 flex-col outline-none" :aria-busy="catalog.loaded ? undefined : true">
                  <RouterView v-if="catalog.loaded" />
                  <PageBody v-else><EmptyState class="flex items-center gap-2"><Spinner :size="12" />Loading…</EmptyState></PageBody>
                </main>
              </ResizablePanel>
              <template v-if="showsAssistant">
                <ResizableHandle v-if="!assistantOnly" aria-label="Resize the Assistant" />
                <ResizablePanel id="shell-assistant" :order="2" class="flex" :class="{ 'basis-full!': assistantOnly }" v-bind="assistantOnly ? {} : assistantPane">
                  <main v-if="assistantOnly" id="main" ref="assistantContent" tabindex="-1" class="flex min-w-0 flex-1" aria-label="Assistant"><AssistantPanel :view="assistant.view!" /></main>
                  <AssistantPanel v-else :view="assistant.view!" />
                </ResizablePanel>
              </template>
            </ResizablePanelGroup>
          </div>
          <nav v-if="single && onChain" class="flex shrink-0 items-center justify-around gap-1 border-t border-line bg-bg2 px-1" aria-label="Workspace panes">
            <Button variant="ghost" class="min-h-10 px-2" @click="showNavigator">Work</Button>
            <Button variant="ghost" class="min-h-10 px-2" :aria-pressed="!assistantOnly && route.query.context !== '1' && !!route.query.card && route.query.workview !== 'tab'" @click="showAgent">Agent</Button>
            <Button variant="ghost" class="min-h-10 px-2" data-context-toggle :aria-pressed="contextShown" @click="toggleContext">Context</Button>
            <Button variant="ghost" class="min-h-10 px-2" data-assistant-toggle :aria-pressed="assisting" @click="toggleAssistant">Assistant</Button>
          </nav>
        </ResizablePanel>
      </ResizablePanelGroup>
    </div>
    <div role="status" class="sr-only">{{ waits }}</div>
    <NewChain v-if="creating && !offline && catalog.loaded" @close="closeNew()" />
    <CommandPalette v-if="!blank" v-model:open="finding" />
    <KeysHelp v-if="!blank" v-model:open="listingKeys" />
    <Toaster :duration="2800" position="bottom-center" />
  </TooltipProvider>
</template>

<style scoped>
.workspace-grid {
  display: grid;
  grid-template: "rail main" minmax(0, 1fr) / 56px minmax(0, 1fr);
}
.workspace-main { grid-area: main; }
@media (900px <= width < 1280px) {
  .workspace-grid { grid-template-columns: 48px minmax(0, 1fr); }
}
@media (width < 900px) {
  .workspace-grid { grid-template: "main" minmax(0, 1fr) / minmax(0, 1fr); }
}
</style>
