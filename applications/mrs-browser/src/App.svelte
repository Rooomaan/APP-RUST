<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Webview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { LogicalPosition, LogicalSize } from "@tauri-apps/api/dpi";

  type Tab = { id: string; title: string; address: string; view: Webview; loading: boolean };
  type Favorite = { title: string; url: string };
  type HistoryEntry = { title: string; url: string; visitedAt: number };
  const appWindow = getCurrentWindow();
  let tabs: Tab[] = $state([]);
  let activeId = $state("");
  let address = $state("");
  let addressInput: HTMLInputElement;
  let nextId = 1;
  let favorites: Favorite[] = $state([]);
  let closedTabs: string[] = $state([]);
  let historyEntries: HistoryEntry[] = $state([]);
  let showHistory = $state(false);
  let historyQuery = $state("");
  let showFavoritesManager = $state(false);
  let menuOpen = $state(false);
  let errorMessage = $state("");
  let resizeObserver: ResizeObserver | undefined;

  const activeTab = $derived(tabs.find((tab) => tab.id === activeId));
  const isFavorite = $derived(!!activeTab && favorites.some((item) => item.url === activeTab.address));
  const filteredHistory = $derived(historyEntries.filter((entry) => `${entry.title} ${entry.url}`.toLowerCase().includes(historyQuery.trim().toLowerCase())));

  async function bounds(view: Webview) {
    const scale = await appWindow.scaleFactor();
    const size = await appWindow.innerSize();
    const width = size.width / scale;
    const height = size.height / scale;
    const top = 136;
    await view.setPosition(new LogicalPosition(0, top));
    await view.setSize(new LogicalSize(width, Math.max(100, height - top)));
  }

  function persistFavorites() {
    try { localStorage.setItem("mrs-browser-favorites", JSON.stringify(favorites)); } catch {}
  }

  function persistHistory() {
    try { localStorage.setItem("mrs-browser-history", JSON.stringify(historyEntries.slice(0, 500))); } catch {}
  }

  function persistSession() {
    try {
      localStorage.setItem("mrs-browser-session", JSON.stringify({
        urls: tabs.map((tab) => tab.address).filter(Boolean),
        activeIndex: Math.max(0, tabs.findIndex((tab) => tab.id === activeId))
      }));
    } catch {}
  }

  function recordVisit(url: string, title = hostName(url)) {
    if (!/^https?:\/\//i.test(url)) return;
    historyEntries = [{ title: title || hostName(url), url, visitedAt: Date.now() }, ...historyEntries.filter((entry) => entry.url !== url)].slice(0, 500);
    persistHistory();
  }

  async function toggleFavoritesManager() {
    showFavoritesManager = !showFavoritesManager;
    showHistory = false;
    if (activeTab) {
      if (showFavoritesManager) await activeTab.view.hide().catch(() => {});
      else await activeTab.view.show().catch(() => {});
    }
    menuOpen = false;
  }

  async function clearBrowserData() {
    if (!window.confirm("Effacer les cookies, le stockage des sites et le cache des onglets ouverts ? Tu pourrais être déconnecté de certains sites.")) return;
    errorMessage = "Nettoyage des données…";
    try {
      for (const tab of tabs) await tab.view.clearAllBrowsingData();
      historyEntries = [];
      closedTabs = [];
      persistHistory();
      try { localStorage.removeItem("mrs-browser-closed-tabs"); } catch {}
      await Promise.all(tabs.map((tab) => tab.view.eval("location.reload();").catch(() => {})));
      errorMessage = "Données des sites effacées.";
    } catch (error) {
      errorMessage = `Nettoyage incomplet : ${String(error)}`;
    }
    menuOpen = false;
  }

  function clearHistory() {
    historyEntries = [];
    historyQuery = "";
    persistHistory();
  }

  function removeHistoryEntry(url: string) {
    historyEntries = historyEntries.filter((entry) => entry.url !== url);
    persistHistory();
  }

  async function toggleHistoryPanel() {
    showFavoritesManager = false;
    showHistory = !showHistory;
    if (activeTab) {
      if (showHistory) await activeTab.view.hide().catch(() => {});
      else await activeTab.view.show().catch(() => {});
    }
    menuOpen = false;
  }

  async function openHistoryEntry(url: string) {
    showHistory = false;
    if (activeTab) await activeTab.view.show().catch(() => {});
    address = url;
    await navigate();
  }

  function formatVisitTime(timestamp: number) {
    return new Intl.DateTimeFormat("fr-FR", { dateStyle: "short", timeStyle: "short" }).format(timestamp);
  }

  function isSafeHttpUrl(value: unknown): value is string {
    if (typeof value !== "string") return false;
    try {
      const parsed = new URL(value);
      return (parsed.protocol === "https:" || parsed.protocol === "http:") && !!parsed.hostname;
    } catch { return false; }
  }

  function hostName(value: string) {
    try { return new URL(value).hostname.replace(/^www\./, "") || "Nouvel onglet"; }
    catch { return "Nouvel onglet"; }
  }

  async function createTab(initial = "https://www.google.com/") {
    const id = `tab-${nextId++}`;
    const size = await appWindow.innerSize();
    const scale = await appWindow.scaleFactor();
    const view = new Webview(appWindow, id, {
      url: initial,
      x: 0,
      y: 136,
      width: size.width / scale,
      height: Math.max(100, size.height / scale - 136),
      focus: true,
      devtools: false,
      dragDropEnabled: true
    });

    const tab: Tab = { id, title: hostName(initial), address: initial, view, loading: true };
    tabs = [...tabs, tab];
    await activateTab(id);
    persistSession();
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
      if (tab.id === id) await tab.view.show().catch(() => {});
      else await tab.view.hide().catch(() => {});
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
    if (tab.address && !tab.address.startsWith("https://www.google.com/")) {
      closedTabs = [tab.address, ...closedTabs.filter((url) => url !== tab.address)].slice(0, 20);
      try { localStorage.setItem("mrs-browser-closed-tabs", JSON.stringify(closedTabs)); } catch {}
    }
    tabs = tabs.filter((item) => item.id !== id);
    persistSession();
    await invoke("tab_close", { label: tab.id }).catch(() => {});
    if (tabs.length === 0) await createTab();
    else if (wasActive) {
      await activateTab(tabs[Math.max(0, index - 1)].id);
      persistSession();
    }
  }

  async function navigate() {
    if (!activeTab) return;
    errorMessage = "";
    try {
      const target = await invoke<string>("navigate_tab", { label: activeTab.id, address });
      activeTab.address = target;
      activeTab.title = hostName(target);
      recordVisit(target, activeTab.title);
      persistSession();
      await activeTab.view.setFocus().catch(() => {});
    } catch (error) {
      errorMessage = String(error);
    }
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
    if (current && current !== activeTab.address) {
      activeTab.address = current;
      address = current;
      activeTab.title = hostName(current);
      recordVisit(current, activeTab.title);
      persistSession();
    }
  }

  function focusAddress() {
    addressInput?.focus();
    addressInput?.select();
  }

  function removeFavorite(url: string) {
    favorites = favorites.filter((item) => item.url !== url);
    persistFavorites();
  }

  function renameFavorite(url: string) {
    const item = favorites.find((favorite) => favorite.url === url);
    if (!item) return;
    const next = window.prompt("Nom du favori", item.title);
    if (next === null) return;
    const title = next.trim();
    if (!title) return;
    favorites = favorites.map((favorite) => favorite.url === url ? { ...favorite, title } : favorite);
    persistFavorites();
  }

  function moveFavorite(url: string, direction: -1 | 1) {
    const index = favorites.findIndex((item) => item.url === url);
    const target = index + direction;
    if (index < 0 || target < 0 || target >= favorites.length) return;
    const next = [...favorites];
    [next[index], next[target]] = [next[target], next[index]];
    favorites = next;
    persistFavorites();
  }

  function toggleFavorite() {
    if (!activeTab) return;
    if (favorites.some((item) => item.url === activeTab.address)) {
      favorites = favorites.filter((item) => item.url !== activeTab.address);
    } else {
      favorites = [...favorites, { title: activeTab.title || hostName(activeTab.address), url: activeTab.address }];
    }
    persistFavorites();
  }

  async function openFavorite(url: string) {
    showFavoritesManager = false;
    showHistory = false;
    if (activeTab) await activeTab.view.show().catch(() => {});
    address = url;
    await navigate();
  }

  async function reopenClosedTab() {
    const [url, ...remaining] = closedTabs;
    if (!url) return;
    closedTabs = remaining;
    try { localStorage.setItem("mrs-browser-closed-tabs", JSON.stringify(closedTabs)); } catch {}
    await createTab(url);
  }

  async function duplicateTab() {
    if (activeTab) await createTab(activeTab.address);
    menuOpen = false;
  }

  async function copyAddress() {
    if (!activeTab) return;
    try { await navigator.clipboard.writeText(activeTab.address); } catch { errorMessage = "Impossible de copier l’adresse."; }
    menuOpen = false;
  }

  function onKeydown(event: KeyboardEvent) {
    const key = event.key.toLowerCase();
    if (event.ctrlKey && event.shiftKey && key === "t") {
      event.preventDefault(); reopenClosedTab();
    } else if (event.ctrlKey && key === "l") {
      event.preventDefault(); focusAddress();
    } else if (event.ctrlKey && key === "t") {
      event.preventDefault(); createTab();
    } else if (event.ctrlKey && key === "w") {
      event.preventDefault(); if (activeId) closeTab(activeId);
    } else if (event.ctrlKey && key === "r") {
      event.preventDefault(); reload();
    } else if (event.ctrlKey && key === "d") {
      event.preventDefault(); toggleFavorite();
    } else if (event.ctrlKey && event.shiftKey && key === "delete") {
      event.preventDefault(); clearBrowserData();
    } else if (event.ctrlKey && event.shiftKey && key === "o") {
      event.preventDefault(); toggleFavoritesManager();
    } else if (event.ctrlKey && key === "h") {
      event.preventDefault(); toggleHistoryPanel();
    } else if (event.ctrlKey && key === "tab") {
      event.preventDefault();
      if (tabs.length > 1) {
        const index = tabs.findIndex((tab) => tab.id === activeId);
        const next = (index + (event.shiftKey ? -1 : 1) + tabs.length) % tabs.length;
        activateTab(tabs[next].id);
      }
    } else if (event.ctrlKey && /^[1-8]$/.test(key)) {
      event.preventDefault();
      const selected = tabs[Number(key) - 1];
      if (selected) activateTab(selected.id);
    } else if (event.ctrlKey && key === "9") {
      event.preventDefault();
      if (tabs.length) activateTab(tabs[tabs.length - 1].id);
    } else if (event.altKey && event.key === "ArrowLeft") {
      event.preventDefault(); goBack();
    } else if (event.altKey && event.key === "ArrowRight") {
      event.preventDefault(); goForward();
    } else if (event.key === "Escape") {
      menuOpen = false;
      if ((showHistory || showFavoritesManager) && activeTab) activeTab.view.show().catch(() => {});
      showHistory = false;
      showFavoritesManager = false;
      errorMessage = "";
    }
  }

  onMount(() => {
    try {
      const saved = JSON.parse(localStorage.getItem("mrs-browser-favorites") || "[]");
      if (Array.isArray(saved)) favorites = saved.filter((item) => item && isSafeHttpUrl(item.url) && typeof item.title === "string").slice(0, 200);
    } catch { favorites = []; }
    try {
      const savedHistory = JSON.parse(localStorage.getItem("mrs-browser-history") || "[]");
      if (Array.isArray(savedHistory)) historyEntries = savedHistory.filter((item) => item && isSafeHttpUrl(item.url) && typeof item.visitedAt === "number" && Number.isFinite(item.visitedAt)).slice(0, 500);
    } catch { historyEntries = []; }
    try {
      const savedClosed = JSON.parse(localStorage.getItem("mrs-browser-closed-tabs") || "[]");
      if (Array.isArray(savedClosed)) closedTabs = savedClosed.filter((url) => isSafeHttpUrl(url)).slice(0, 20);
    } catch { closedTabs = []; }
    try {
      const savedSession = JSON.parse(localStorage.getItem("mrs-browser-session") || "[]");
      const urls = Array.isArray(savedSession)
        ? savedSession.filter((url: unknown) => isSafeHttpUrl(url)).slice(0, 12)
        : Array.isArray(savedSession?.urls)
          ? savedSession.urls.filter((url: unknown) => isSafeHttpUrl(url)).slice(0, 12)
          : [];
      const requestedIndex = Array.isArray(savedSession) ? urls.length - 1 : Number(savedSession?.activeIndex ?? urls.length - 1);
      const activeIndex = Number.isFinite(requestedIndex) ? requestedIndex : urls.length - 1;
      if (urls.length) {
        void (async () => {
          for (const url of urls) await createTab(url);
          const selected = tabs[Math.min(Math.max(0, activeIndex), tabs.length - 1)];
          if (selected) {
            await activateTab(selected.id);
            persistSession();
          }
        })();
      } else {
        createTab();
      }
    } catch { createTab(); }
    const resize = () => {
      for (const tab of tabs) bounds(tab.view).catch(() => {});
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
        <button class="favorite-toggle" class:marked={isFavorite} type="button" onclick={toggleFavorite} title={isFavorite ? "Retirer des favoris (Ctrl+D)" : "Ajouter aux favoris (Ctrl+D)"}>{isFavorite ? "★" : "☆"}</button>
        <input bind:this={addressInput} bind:value={address} spellcheck="false" autocomplete="off" placeholder="Rechercher sur Google ou saisir une adresse" />
        <button class="go-button" type="submit" aria-label="Naviguer">↵</button>
      </form>
      <button class="tool-button menu" title="Menu du navigateur" onclick={() => menuOpen = !menuOpen}>⋯</button>
    </div>

    <div class="favorites-bar">
      <span class="favorites-label">FAVORIS</span>
      {#each favorites as favorite (favorite.url)}
        <button class="favorite-item" onclick={() => openFavorite(favorite.url)} title={favorite.url}>
          <span class="favorite-icon">✦</span><span>{favorite.title}</span>
        </button>
      {/each}
      {#if favorites.length === 0}<span class="favorites-empty">Ajoutez une page avec ☆ ou Ctrl+D</span>{/if}
    </div>
  </header>

  {#if menuOpen}
    <div class="menu-panel">
      <button onclick={duplicateTab}>Dupliquer l’onglet</button>
      <button onclick={reopenClosedTab} disabled={closedTabs.length === 0}>Rouvrir l’onglet fermé <kbd>Ctrl+Maj+T</kbd></button>
      <button onclick={copyAddress}>Copier l’adresse</button>
      <button onclick={toggleHistoryPanel}>Historique <kbd>Ctrl+H</kbd></button>
      <button onclick={clearBrowserData}>Effacer les données des sites…</button>
      <button onclick={toggleFavoritesManager}>Gérer les favoris <kbd>Ctrl+Maj+O</kbd></button>
      <button onclick={() => { toggleFavorite(); menuOpen = false; }}>{isFavorite ? "Retirer des favoris" : "Ajouter aux favoris"} <kbd>Ctrl+D</kbd></button>
      <div class="menu-divider"></div>
      <button onclick={() => { createTab(); menuOpen = false; }}>Nouvel onglet <kbd>Ctrl+T</kbd></button>
    </div>
  {/if}

  {#if showFavoritesManager}
    <aside class="history-panel favorites-manager">
      <div class="history-heading">
        <div><strong>Favoris</strong><small>{favorites.length} éléments · réorganisables</small></div>
        <div class="history-actions"><button class="history-close" onclick={toggleFavoritesManager} aria-label="Fermer">×</button></div>
      </div>
      {#if favorites.length === 0}
        <p class="history-empty">Aucun favori enregistré.</p>
      {:else}
        <div class="history-list">
          {#each favorites as favorite, index (favorite.url)}
            <div class="history-entry-row">
              <button class="history-entry" onclick={() => { showFavoritesManager = false; openFavorite(favorite.url); }} title={favorite.url}>
                <span class="history-entry-title">{favorite.title}</span>
                <span class="history-entry-url">{favorite.url}</span>
              </button>
              <div class="favorite-manage-actions">
                <button onclick={() => moveFavorite(favorite.url, -1)} disabled={index === 0} title="Monter">↑</button>
                <button onclick={() => moveFavorite(favorite.url, 1)} disabled={index === favorites.length - 1} title="Descendre">↓</button>
                <button onclick={() => renameFavorite(favorite.url)} title="Renommer">✎</button>
                <button class="favorite-delete" onclick={() => removeFavorite(favorite.url)} title="Supprimer">×</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </aside>
  {/if}

  {#if showHistory}
    <aside class="history-panel">
      <div class="history-heading">
        <div><strong>Historique</strong><small>{historyEntries.length} visites récentes</small></div>
        <div class="history-actions">
          <button onclick={clearHistory} disabled={historyEntries.length === 0}>Effacer</button>
          <button class="history-close" onclick={toggleHistoryPanel} aria-label="Fermer">×</button>
        </div>
      </div>
      <input class="history-search" bind:value={historyQuery} placeholder="Rechercher dans l’historique…" aria-label="Rechercher dans l’historique" />
      {#if historyEntries.length === 0}
        <p class="history-empty">Aucune page visitée pour le moment.</p>
      {:else if filteredHistory.length === 0}
        <p class="history-empty">Aucun résultat pour cette recherche.</p>
      {:else}
        <div class="history-list">
          {#each filteredHistory as entry (entry.url)}
            <div class="history-entry-row">
              <button class="history-entry" onclick={() => openHistoryEntry(entry.url)} title={entry.url}>
                <span class="history-entry-title">{entry.title}</span>
                <span class="history-entry-url">{entry.url}</span>
                <time>{formatVisitTime(entry.visitedAt)}</time>
              </button>
              <button class="history-remove" onclick={() => removeHistoryEntry(entry.url)} aria-label="Supprimer cette entrée" title="Supprimer">×</button>
            </div>
          {/each}
        </div>
      {/if}
    </aside>
  {/if}

  <div class="webview-hint">
    <span class="status-pulse"></span>
    <span>{errorMessage || (activeTab ? activeTab.title : "Prêt")}</span>
    <span class="hint-right">WebView2 · moteur Windows</span>
  </div>
</div>
