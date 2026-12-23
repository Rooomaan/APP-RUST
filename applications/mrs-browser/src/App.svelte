<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Webview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { LogicalPosition, LogicalSize } from "@tauri-apps/api/dpi";

  type Tab = { id: string; title: string; address: string; view: Webview; loading: boolean };
  const appWindow = getCurrentWindow();
  let tabs: Tab[] = $state([]);
  let activeId = $state("");
  let address = $state("");
  let addressInput: HTMLInputElement;
  let nextId = 1;
  let resizeObserver: ResizeObserver | undefined;

  const activeTab = $derived(tabs.find((tab) => tab.id === activeId));

  async function bounds(view: Webview) {
    const scale = await appWindow.scaleFactor();
    const size = await appWindow.innerSize();
    const width = size.width / scale;
    const height = size.height / scale;
    const top = 108;
    await view.setPosition(new LogicalPosition(0, top));
    await view.setSize(new LogicalSize(width, Math.max(100, height - top)));
  }

  async function createTab(initial = "https://www.google.com/") {
    const id = `tab-${nextId++}`;
    const size = await appWindow.innerSize();
    const scale = await appWindow.scaleFactor();
    const view = new Webview(appWindow, id, {
      url: initial,
      x: 0,
      y: 108,
      width: size.width / scale,
      height: Math.max(100, size.height / scale - 108),
      focus: true,
      devtools: false,
      dragDropEnabled: true
    });

    const tab: Tab = { id, title: "Nouvel onglet", address: initial, view, loading: true };
    tabs = [...tabs, tab];
    await activateTab(id);
    view.once("tauri://created", async () => {
      tab.loading = false;
      await bounds(view);
      await view.setFocus();
    });
    view.once("tauri://error", () => {
      tab.loading = false;
      tab.title = "Erreur de chargement";
    });
  }

  async function activateTab(id: string) {
    for (const tab of tabs) {
      if (tab.id === id) {
        await tab.view.show().catch(() => {});
      } else {
        await tab.view.hide().catch(() => {});
      }
    }
    activeId = id;
    const selected = tabs.find((tab) => tab.id === id);
    if (selected) {
      address = selected.address;
      await selected.view.setFocus().catch(() => {});
    }
  }

  async function closeTab(id: string) {
    const index = tabs.findIndex((tab) => tab.id === id);
    if (index < 0) return;
    const wasActive = activeId === id;
    const tab = tabs[index];
    tabs = tabs.filter((item) => item.id !== id);
    await invoke("tab_close", { label: tab.id }).catch(() => {});
    if (tabs.length === 0) {
      await createTab();
    } else if (wasActive) {
      await activateTab(tabs[Math.max(0, index - 1)].id);
    }
  }

  function normalizeForDisplay(value: string) {
    return value;
  }

  async function navigate() {
    if (!activeTab) return;
    const target = await invoke<string>("navigate_tab", {
      label: activeTab.id,
      address
    });
    activeTab.address = target;
    activeTab.title = hostName(target);
    await activeTab.view.setFocus().catch(() => {});
  }

  function hostName(value: string) {
    try { return new URL(value).hostname.replace(/^www\./, "") || "Nouvel onglet"; }
    catch { return "Nouvel onglet"; }
  }

  async function goBack() {
    if (activeTab) await invoke("tab_back", { label: activeTab.id }).catch(() => {});
  }
  async function goForward() {
    if (activeTab) await invoke("tab_forward", { label: activeTab.id }).catch(() => {});
  }
  async function reload() {
    if (activeTab) await invoke("tab_reload", { label: activeTab.id }).catch(() => {});
  }

  async function syncAddress() {
    if (!activeTab) return;
    const current = await invoke<string>("tab_current_url", { label: activeTab.id }).catch(() => "");
    if (current) {
      activeTab.address = current;
      address = current;
      activeTab.title = hostName(current);
    }
  }

  function focusAddress() {
    addressInput?.focus();
    addressInput?.select();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.ctrlKey && event.key.toLowerCase() === "l") {
      event.preventDefault();
      focusAddress();
    } else if (event.ctrlKey && event.key.toLowerCase() === "t") {
      event.preventDefault();
      createTab();
    } else if (event.ctrlKey && event.key.toLowerCase() === "w") {
      event.preventDefault();
      if (activeId) closeTab(activeId);
    } else if (event.ctrlKey && event.key.toLowerCase() === "r") {
      event.preventDefault();
      reload();
    } else if (event.altKey && event.key === "ArrowLeft") {
      event.preventDefault();
      goBack();
    } else if (event.altKey && event.key === "ArrowRight") {
      event.preventDefault();
      goForward();
    } else if (event.ctrlKey && event.key === "Tab") {
      event.preventDefault();
      if (tabs.length > 1) {
        const index = tabs.findIndex((tab) => tab.id === activeId);
        const next = (index + (event.shiftKey ? -1 : 1) + tabs.length) % tabs.length;
        activateTab(tabs[next].id);
      }
    }
  }

  onMount(() => {
    createTab();
    const resize = () => {
      if (activeTab) bounds(activeTab.view);
      for (const tab of tabs) if (tab.id !== activeId) bounds(tab.view);
    };
    window.addEventListener("resize", resize);
    const poll = window.setInterval(syncAddress, 1800);
    return () => {
      window.removeEventListener("resize", resize);
      window.clearInterval(poll);
      resizeObserver?.disconnect();
    };
  });
</script>

<svelte:window onkeydown={onKeydown} />

<div class="browser">
  <header class="chrome">
    <div class="tab-strip">
      <div class="brand"><span class="brand-mark">M</span><span>MRS</span></div>
      <div class="tabs">
        {#each tabs as tab (tab.id)}
          <button class:active={tab.id === activeId} class="tab" onclick={() => activateTab(tab.id)} title={tab.address}>
            <span class="tab-dot"></span>
            <span class="tab-title">{tab.title}</span>
            {#if tab.loading}<span class="loading"></span>{/if}
            <span class="tab-close" role="button" aria-label="Fermer l'onglet" onclick={(event) => { event.stopPropagation(); closeTab(tab.id); }}>×</span>
          </button>
        {/each}
      </div>
      <button class="new-tab" onclick={() => createTab()} title="Nouvel onglet (Ctrl+T)">+</button>
      <div class="window-spacer"></div>
    </div>

    <div class="toolbar">
      <div class="nav-actions">
        <button class="tool-button" onclick={goBack} title="Précédent (Alt+←)">←</button>
        <button class="tool-button" onclick={goForward} title="Suivant (Alt+→)">→</button>
        <button class="tool-button" onclick={reload} title="Actualiser (Ctrl+R)">↻</button>
        <button class="tool-button home" onclick={() => { address = "https://www.google.com/"; navigate(); }} title="Accueil">⌂</button>
      </div>
      <form class="address-form" onsubmit={(event) => { event.preventDefault(); navigate(); }}>
        <span class="secure">◈</span>
        <input bind:this={addressInput} bind:value={address} spellcheck="false" autocomplete="off" placeholder="Rechercher ou saisir une adresse" />
        <button class="go-button" type="submit" aria-label="Naviguer">↵</button>
      </form>
      <button class="tool-button menu" title="Menu" onclick={focusAddress}>⋯</button>
    </div>
  </header>

  <div class="webview-hint">
    <span class="status-pulse"></span>
    <span>{activeTab ? activeTab.title : "Prêt"}</span>
    <span class="hint-right">WebView2 · moteur Windows</span>
  </div>
</div>