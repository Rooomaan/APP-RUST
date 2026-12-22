<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  type Entry = {
    name: string;
    path: string;
    isDir: boolean;
    isHidden: boolean;
    size: number | null;
    modified: number | null;
  };
  type Directory = { path: string; parent: string | null; entries: Entry[] };

  let currentPath = $state("");
  let entries = $state<Entry[]>([]);
  let expanded = $state(new Set<string>());
  let children = $state(new Map<string, Entry[]>());
  let loading = $state(new Set<string>());
  let filter = $state("");
  let showHidden = $state(false);
  let error = $state("");
  let drives = $state<string[]>([]);
  let selected = $state("");
  let history = $state<string[]>([]);
  let historyIndex = $state(-1);

  async function readDirectory(path: string): Promise<Entry[]> {
    const result = await invoke<Directory>("list_directory", { path, showHidden });
    return result.entries;
  }

  async function navigate(path: string, addHistory = true) {
    error = "";
    try {
      const result = await invoke<Directory>("list_directory", { path, showHidden });
      currentPath = result.path;
      entries = result.entries;
      selected = result.path;
      if (addHistory) {
        history = [...history.slice(0, historyIndex + 1), result.path];
        historyIndex = history.length - 1;
      }
    } catch (e) {
      error = String(e);
    }
  }

  async function toggleFolder(entry: Entry) {
    if (!entry.isDir) return;
    if (expanded.has(entry.path)) {
      expanded = new Set([...expanded].filter(p => p !== entry.path));
      return;
    }
    expanded = new Set([...expanded, entry.path]);
    if (!children.has(entry.path)) {
      loading = new Set([...loading, entry.path]);
      try {
        children = new Map([...children, [entry.path, await readDirectory(entry.path)]]);
      } catch {
        children = new Map([...children, [entry.path, []]]);
      } finally {
        loading = new Set([...loading].filter(p => p !== entry.path));
      }
    }
  }

  async function selectEntry(entry: Entry) {
    selected = entry.path;
    if (entry.isDir) await navigate(entry.path);
  }

  async function refresh() {
    children = new Map();
    expanded = new Set();
    if (currentPath) await navigate(currentPath, false);
  }

  function goBack() {
    if (historyIndex > 0) {
      historyIndex -= 1;
      navigate(history[historyIndex], false);
    }
  }

  function goForward() {
    if (historyIndex < history.length - 1) {
      historyIndex += 1;
      navigate(history[historyIndex], false);
    }
  }

  function formatSize(size: number | null) {
    if (size === null) return "—";
    if (size < 1024) return size + " o";
    if (size < 1024 * 1024) return (size / 1024).toFixed(1) + " Ko";
    if (size < 1024 * 1024 * 1024) return (size / 1024 / 1024).toFixed(1) + " Mo";
    return (size / 1024 / 1024 / 1024).toFixed(2) + " Go";
  }

  function matches(entry: Entry) {
    return !filter || entry.name.toLowerCase().includes(filter.toLowerCase());
  }

  async function init() {
    try {
      drives = await invoke<string[]>("get_drives");
      if (drives.length) await navigate(drives[0]);
    } catch (e) {
      error = String(e);
    }
  }

  init();
</script>

<svelte:head>
  <title>MRS Explorer</title>
</svelte:head>

<div class="shell">
  <header class="topbar">
    <div class="brand"><div class="brand-mark">M</div><div><strong>MRS Explorer</strong><small>FILE WORKSPACE</small></div></div>
    <div class="toolbar">
      <button onclick={goBack} disabled={historyIndex <= 0} title="Précédent">←</button>
      <button onclick={goForward} disabled={historyIndex >= history.length - 1} title="Suivant">→</button>
      <button onclick={() => currentPath && navigate(currentPath, false)} title="Actualiser">↻</button>
      <div class="address"><span>⌂</span><input bind:value={currentPath} onkeydown={(e) => e.key === "Enter" && navigate(currentPath)} aria-label="Chemin du dossier" /></div>
      <button class="icon-button" onclick={() => { showHidden = !showHidden; refresh(); }} title="Afficher les éléments masqués">{showHidden ? "◉" : "◎"}</button>
    </div>
    <div class="top-actions"><span class="status-dot"></span><span>LOCAL</span></div>
  </header>

  <div class="workspace">
    <aside class="sidebar">
      <div class="section-label">EMPLACEMENTS</div>
      <button class="nav-item" onclick={() => drives[0] && navigate(drives[0])}><span>▣</span> Ce PC</button>
      <div class="section-label drive-label">LECTEURS</div>
      {#each drives as drive}
        <button class:active={currentPath.toLowerCase() === drive.toLowerCase()} class="nav-item" onclick={() => navigate(drive)}><span>▤</span>{drive}</button>
      {/each}
      <div class="sidebar-foot"><span class="status-dot"></span> Accès direct au système de fichiers</div>
    </aside>

    <main class="main">
      <div class="content-head">
        <div><div class="eyebrow">EXPLORATEUR</div><h1>{currentPath.split(/[\\/]/).filter(Boolean).at(-1) || "Ce PC"}</h1><p>{entries.length} éléments dans ce dossier</p></div>
        <div class="view-actions"><input class="search" bind:value={filter} placeholder="Filtrer ce dossier…" /><button onclick={refresh}>Actualiser</button></div>
      </div>
      {#if error}<div class="error">{error}</div>{/if}
      <div class="file-list">
        <div class="list-head"><span>NOM</span><span>TYPE</span><span>TAILLE</span></div>
        {#if entries.filter(matches).length === 0}
          <div class="empty">Aucun élément à afficher.</div>
        {/if}
        {#each entries.filter(matches) as entry (entry.path)}
          <button class:chosen={selected === entry.path} class="file-row" onclick={() => selectEntry(entry)} ondblclick={() => entry.isDir && navigate(entry.path)}>
            <span class="file-name"><span class:folder={entry.isDir} class="file-icon">{entry.isDir ? "▰" : "▤"}</span>{entry.name}</span>
            <span class="muted">{entry.isDir ? "Dossier" : "Fichier"}</span>
            <span class="muted">{formatSize(entry.size)}</span>
          </button>
        {/each}
      </div>
    </main>

    <aside class="tree-panel">
      <div class="tree-heading"><div><div class="eyebrow">NAVIGATION</div><strong>Arborescence</strong></div><span class="tree-count">{expanded.size} ouverts</span></div>
      <div class="tree-scroll">
        {#each drives as drive}
          <div class="tree-node">
            <div class:current={currentPath.toLowerCase() === drive.toLowerCase()} class="tree-line">
              <button class="twisty" onclick={async () => {
                const fake: Entry = {name: drive, path: drive, isDir: true, isHidden: false, size: null, modified: null};
                await toggleFolder(fake);
              }}>{expanded.has(drive) ? "⌄" : "›"}</button>
              <button class="tree-label" onclick={() => navigate(drive)}><span>▣</span>{drive}</button>
            </div>
            {#if expanded.has(drive)}
              {#if loading.has(drive)}<div class="tree-loading">Chargement…</div>{:else}
                {#each (children.get(drive) || []).filter(e => e.isDir && matches(e)) as child (child.path)}
                  {@render TreeBranch(child, 1, expanded, children, loading, toggleFolder, navigate, currentPath, matches)}
                {/each}
              {/if}
            {/if}
          </div>
        {/each}
      </div>
      <div class="tree-footer">Développez plusieurs branches indépendamment</div>
    </aside>
  </div>
</div>

{#snippet TreeBranch(child: Entry, level: number, expanded: Set<string>, children: Map<string, Entry[]>, loading: Set<string>, toggleFolder: (entry: Entry) => Promise<void>, navigate: (path: string) => Promise<void>, currentPath: string, matches: (entry: Entry) => boolean)}
  <div class="tree-node" style:--level={level}>
    <div class:current={currentPath.toLowerCase() === child.path.toLowerCase()} class="tree-line">
      <button class="twisty" onclick={() => toggleFolder(child)}>{expanded.has(child.path) ? "⌄" : "›"}</button>
      <button class="tree-label" onclick={() => navigate(child.path)}><span>▰</span>{child.name}</button>
    </div>
    {#if expanded.has(child.path)}
      {#if loading.has(child.path)}<div class="tree-loading">Chargement…</div>{:else}
        {#each (children.get(child.path) || []).filter(e => e.isDir && matches(e)) as nested (nested.path)}
          {@render TreeBranch(nested, level + 1, expanded, children, loading, toggleFolder, navigate, currentPath, matches)}
        {/each}
      {/if}
    {/if}
  </div>
{/snippet}
