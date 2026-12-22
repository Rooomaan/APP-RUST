<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  type Entry = { name:string; path:string; isDir:boolean; isHidden:boolean; size:number|null; modified:number|null };
  type Directory = { path:string; parent:string|null; entries:Entry[] };
  type ViewMode = "list" | "grid";
  type SortKey = "name" | "type" | "size" | "modified";
  type Tab = { id:number; path:string; title:string };

  let currentPath = $state("");
  let entries = $state<Entry[]>([]);
  let drives = $state<string[]>([]);
  let expanded = $state(new Set<string>());
  let children = $state(new Map<string,Entry[]>());
  let loading = $state(new Set<string>());
  let selected = $state("");
  let filter = $state("");
  let showHidden = $state(false);
  let error = $state("");
  let busy = $state(false);
  let view = $state<ViewMode>("list");
  let sortBy = $state<SortKey>("name");
  let ascending = $state(true);
  let detailsOpen = $state(true);
  let treeOpen = $state(true);
  let settingsOpen = $state(false);
  let compact = $state(false);
  let accent = $state("blue");
  let tabs = $state<Tab[]>([]);
  let activeTab = $state(0);
  let nextTabId = $state(1);
  let history = $state<string[]>([]);
  let historyIndex = $state(-1);
  let selectedEntry = $derived(entries.find(e => e.path === selected) ?? null);
  let visibleEntries = $derived(entries.filter(matches).sort(compareEntries));
  let foldersCount = $derived(entries.filter(e=>e.isDir).length);
  let filesCount = $derived(entries.filter(e=>!e.isDir).length);
  let crumbs = $derived(currentPath.split(/[\\/]/).filter(Boolean));

  const presets = [
    {id:"power",name:"Power user",tree:true,details:true,view:"list" as ViewMode,compact:true,hidden:true},
    {id:"minimal",name:"Minimal",tree:false,details:false,view:"list" as ViewMode,compact:false,hidden:false},
    {id:"visual",name:"Visuel",tree:true,details:false,view:"grid" as ViewMode,compact:false,hidden:false},
    {id:"developer",name:"Développeur",tree:true,details:true,view:"list" as ViewMode,compact:true,hidden:true}
  ];

  async function readDirectory(path:string):Promise<Entry[]> {
    const result = await invoke<Directory>("list_directory",{path,showHidden});
    return result.entries;
  }
  async function navigate(path:string,addHistory=true) {
    if(!path.trim()) return;
    busy=true; error="";
    try {
      const result=await invoke<Directory>("list_directory",{path:path.trim(),showHidden});
      currentPath=result.path; entries=result.entries; selected=result.path;
      if(addHistory) {
        history=[...history.slice(0,historyIndex+1),result.path];
        historyIndex=history.length-1;
      }
      const tab=tabs.find(t=>t.id===activeTab);
      if(tab) tabs=tabs.map(t=>t.id===activeTab?{...t,path:result.path,title:folderName(result.path)}:t);
      else { tabs=[{id:activeTab,path:result.path,title:folderName(result.path)}]; }
    } catch(e) { error=String(e); }
    finally { busy=false; }
  }
  async function toggleFolder(entry:Entry) {
    if(!entry.isDir)return;
    if(expanded.has(entry.path)){expanded=new Set([...expanded].filter(p=>p!==entry.path));return;}
    expanded=new Set([...expanded,entry.path]);
    if(!children.has(entry.path)){
      loading=new Set([...loading,entry.path]);
      try{children=new Map([...children,[entry.path,await readDirectory(entry.path)]]);}
      catch(e){error="Impossible de lire "+entry.path+": "+String(e);}
      finally{loading=new Set([...loading].filter(p=>p!==entry.path));}
    }
  }
  async function refresh(){
    children=new Map();
    if(currentPath) await navigate(currentPath,false);
    for(const path of expanded) {
      if(path!==currentPath) {
        try{children=new Map([...children,[path,await readDirectory(path)]]);}catch{}
      }
    }
  }
  function matches(e:Entry){return !filter||e.name.toLocaleLowerCase().includes(filter.toLocaleLowerCase());}
  function compareEntries(a:Entry,b:Entry){
    if(a.isDir!==b.isDir)return a.isDir?-1:1;
    let result=0;
    if(sortBy==="name")result=a.name.localeCompare(b.name,undefined,{numeric:true,sensitivity:"base"});
    if(sortBy==="type")result=(a.isDir?"folder":a.name.split(".").pop()||"file").localeCompare(b.isDir?"folder":b.name.split(".").pop()||"file");
    if(sortBy==="size")result=(a.size??-1)-(b.size??-1);
    if(sortBy==="modified")result=(a.modified??0)-(b.modified??0);
    return ascending?result:-result;
  }
  function folderName(path:string){const parts=path.split(/[\\/]/).filter(Boolean);return parts.at(-1)||path||"Ce PC";}
  function formatSize(size:number|null){if(size===null)return "—";if(size<1024)return size+" o";if(size<1048576)return (size/1024).toFixed(1)+" Ko";if(size<1073741824)return (size/1048576).toFixed(1)+" Mo";return (size/1073741824).toFixed(2)+" Go";}
  function formatDate(ts:number|null){return ts?new Date(ts*1000).toLocaleString("fr-FR",{dateStyle:"short",timeStyle:"short"}):"—";}
  function goBack(){if(historyIndex>0){historyIndex--;navigate(history[historyIndex],false);}}
  function goForward(){if(historyIndex<history.length-1){historyIndex++;navigate(history[historyIndex],false);}}
  function goUp(){const p=currentPath.replace(/[\\/]+$/,"");const i=Math.max(p.lastIndexOf("\\"),p.lastIndexOf("/"));if(i>=0)navigate(p.slice(0,i+1));}
  function openTab(path=currentPath){
    const id=nextTabId++;tabs=[...tabs,{id,path,title:folderName(path)}];activeTab=id;navigate(path,false);
  }
  function switchTab(tab:Tab){activeTab=tab.id;navigate(tab.path,false);}
  function closeTab(id:number){if(tabs.length===1)return;const next=tabs.filter(t=>t.id!==id);tabs=next;if(activeTab===id)switchTab(next[Math.max(0,tabs.findIndex(t=>t.id===id)-1)]??next[0]);}
  function applyPreset(id:string){
    const p=presets.find(x=>x.id===id);if(!p)return;
    treeOpen=p.tree;detailsOpen=p.details;view=p.view;compact=p.compact;showHidden=p.hidden;settingsOpen=false;refresh();
  }
  function toggleSort(key:SortKey){if(sortBy===key)ascending=!ascending;else{sortBy=key;ascending=true;}}
  async function init(){
    try{
      const saved=localStorage.getItem("mrs-explorer-settings");
      if(saved){const s=JSON.parse(saved);treeOpen=s.treeOpen??true;detailsOpen=s.detailsOpen??true;view=s.view??"list";compact=s.compact??false;accent=s.accent??"blue";showHidden=s.showHidden??false;}
    }catch{}
    try{drives=await invoke<string[]>("get_drives");if(drives.length)await navigate(drives[0]);}
    catch(e){error=String(e);}
  }
  $effect(()=>{
    localStorage.setItem("mrs-explorer-settings",JSON.stringify({treeOpen,detailsOpen,view,compact,accent,showHidden}));
  });
  function onKeydown(e:KeyboardEvent){
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="l"){e.preventDefault();document.getElementById("address-input")?.focus();}
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="r"){e.preventDefault();refresh();}
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="t"){e.preventDefault();openTab();}
    if(e.altKey&&e.key==="ArrowLeft"){e.preventDefault();goBack();}
    if(e.altKey&&e.key==="ArrowRight"){e.preventDefault();goForward();}
    if(e.key==="Backspace"&&!(e.target instanceof HTMLInputElement)){e.preventDefault();goUp();}
    if(e.key==="Escape"){filter="";settingsOpen=false;}
  }
  init();
</script>

<svelte:head><title>MRS Explorer</title><meta name="theme-color" content="#10141b"/></svelte:head>
<svelte:window onkeydown={onKeydown}/>

<div class="app-shell" data-accent={accent} class:compact>
  <header class="appbar">
    <div class="brand"><div class="brand-symbol">M</div><div class="brand-copy"><b>MRS <span>Explorer</span></b><small>FILE WORKSPACE</small></div></div>
    <div class="appbar-center"><span class="connection-dot"></span><span>ESPACE LOCAL</span></div>
    <div class="appbar-actions">
      <button class="tool-button" title="Afficher/masquer l'arborescence" onclick={()=>treeOpen=!treeOpen}>▥</button>
      <button class="tool-button" title="Afficher/masquer les détails" onclick={()=>detailsOpen=!detailsOpen}>▤</button>
      <button class:active={settingsOpen} class="tool-button" title="Personnaliser" onclick={()=>settingsOpen=!settingsOpen}>⚙</button>
    </div>
  </header>

  <div class="tabbar">
    <div class="tabs">
      {#each tabs as tab (tab.id)}
        <button class:active={activeTab===tab.id} class="tab" onclick={()=>switchTab(tab)}>
          <span class="tab-glyph">▰</span><span class="tab-title">{tab.title}</span>
          {#if tabs.length>1}<span class="tab-close" role="button" tabindex="0" onclick={(e)=>{e.stopPropagation();closeTab(tab.id);}} onkeydown={(e)=>e.key==="Enter"&&closeTab(tab.id)}>×</span>{/if}
        </button>
      {/each}
    </div>
    <button class="new-tab" title="Nouvel onglet (Ctrl+T)" onclick={()=>openTab()}>＋</button>
  </div>

  <div class="navigation-bar">
    <div class="nav-controls">
      <button class="round-tool" disabled={historyIndex<=0} onclick={goBack} title="Précédent (Alt+←)">←</button>
      <button class="round-tool" disabled={historyIndex>=history.length-1} onclick={goForward} title="Suivant (Alt+→)">→</button>
      <button class="round-tool" onclick={goUp} title="Dossier parent">↑</button>
      <button class="round-tool" onclick={refresh} title="Actualiser (Ctrl+R)">↻</button>
    </div>
    <div class="addressbar">
      <span class="address-icon">⌂</span>
      <input id="address-input" bind:value={currentPath} onkeydown={(e)=>e.key==="Enter"&&navigate(currentPath)} aria-label="Adresse du dossier" spellcheck="false"/>
      <span class="address-hint">CTRL L</span>
    </div>
    <div class="nav-right">
      <label class="searchbox"><span>⌕</span><input bind:value={filter} placeholder="Rechercher dans ce dossier…" /><kbd> / </kbd></label>
    </div>
  </div>

  <div class="main-layout">
    {#if treeOpen}
      <aside class="tree-sidebar">
        <div class="pane-heading"><span>EMPLACEMENTS</span><button class="subtle-button" onclick={()=>treeOpen=false} title="Masquer">‹</button></div>
        <div class="quick-access">
          <div class="group-label">ACCÈS RAPIDE</div>
          <button class="place-row" class:current={currentPath===drives[0]} onclick={()=>drives[0]&&navigate(drives[0])}><span class="place-icon home">⌂</span><span>Ce PC</span></button>
          <div class="group-label drives-label">LECTEURS ET DOSSIERS</div>
          {#each drives as drive}
            <div class="tree-item">
              <div class="tree-row" class:current={currentPath.toLowerCase()===drive.toLowerCase()}>
                <button class="tree-chevron" onclick={()=>toggleFolder({name:drive,path:drive,isDir:true,isHidden:false,size:null,modified:null})}>{expanded.has(drive)?"⌄":"›"}</button>
                <button class="tree-entry" onclick={()=>navigate(drive)}><span class="drive-icon">▣</span><span>{drive}</span></button>
              </div>
              {#if expanded.has(drive)}
                {#if loading.has(drive)}<div class="tree-loading">Lecture…</div>{:else}
                  {#each (children.get(drive)||[]).filter(x=>x.isDir&&matches(x)) as child (child.path)}
                    {@render TreeBranch(child,1)}
                  {/each}
                {/if}
              {/if}
            </div>
          {/each}
        </div>
        <div class="sidebar-bottom"><span class="live-dot"></span><span>Navigation locale</span><span class="sidebar-version">MRS / 01</span></div>
      </aside>
    {/if}

    <main class="file-workspace">
      <div class="workspace-heading">
        <div class="heading-left">
          <div class="eyebrow">EXPLORATEUR DE FICHIERS</div>
          <h1>{folderName(currentPath)}</h1>
          <div class="breadcrumbs">
            <button onclick={()=>drives[0]&&navigate(drives[0])}>Ce PC</button>
            {#each crumbs as crumb,i}
              <span class="crumb-sep">/</span>
              <button class:crumb-current={i===crumbs.length-1} onclick={()=>navigate(crumbs.slice(0,i+1).join(currentPath.includes("\\")?"\\":"/")+(currentPath.includes("\\")?"\\":"/"))}>{crumb}</button>
            {/each}
          </div>
        </div>
        <div class="heading-actions">
          <button class="action-button" class:active={showHidden} onclick={()=>{showHidden=!showHidden;refresh();}} title="Afficher les fichiers masqués">◉ <span>Masqués</span></button>
          <div class="view-switch">
            <button class:active={view==="list"} onclick={()=>view="list"} title="Vue détaillée">☷</button>
            <button class:active={view==="grid"} onclick={()=>view="grid"} title="Vue en grille">▦</button>
          </div>
        </div>
      </div>

      <div class="summary-strip">
        <div class="summary-item"><b>{visibleEntries.length}</b><span>éléments</span></div>
        <i></i><div class="summary-item"><b>{foldersCount}</b><span>dossiers</span></div>
        <i></i><div class="summary-item"><b>{filesCount}</b><span>fichiers</span></div>
        {#if busy}<span class="loading-label"><span class="spinner"></span> Chargement…</span>{/if}
      </div>

      {#if error}<div class="error-banner"><span>!</span><div><b>Impossible d'ouvrir cet emplacement</b><small>{error}</small></div><button onclick={()=>error=""}>×</button></div>{/if}

      {#if view==="list"}
        <section class="list-view">
          <div class="table-head">
            <button class="col-name" onclick={()=>toggleSort("name")}>NOM <span>{sortBy==="name"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-type" onclick={()=>toggleSort("type")}>TYPE <span>{sortBy==="type"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-size" onclick={()=>toggleSort("size")}>TAILLE <span>{sortBy==="size"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-date" onclick={()=>toggleSort("modified")}>MODIFIÉ <span>{sortBy==="modified"?(ascending?"↑":"↓"):"↕"}</span></button>
          </div>
          <div class="file-scroll">
            {#if visibleEntries.length===0}
              <div class="empty-state"><div class="empty-icon">⌕</div><b>{filter?"Aucun résultat":"Ce dossier est vide"}</b><span>{filter?"Essaie avec un autre terme de recherche.":"Les éléments apparaîtront ici."}</span></div>
            {/if}
            {#each visibleEntries as entry (entry.path)}
              <button class="file-row" class:selected={selected===entry.path} onclick={()=>selected=entry.path} ondblclick={()=>entry.isDir&&navigate(entry.path)}>
                <span class="file-cell-name"><span class="file-type-icon" class:folder={entry.isDir}>{entry.isDir?"▰":fileGlyph(entry.name)}</span><span class="file-label">{entry.name}</span>{#if entry.isHidden}<span class="hidden-tag">MASQUÉ</span>{/if}</span>
                <span class="file-cell-type">{entry.isDir?"Dossier":fileType(entry.name)}</span>
                <span class="file-cell-size">{formatSize(entry.size)}</span>
                <span class="file-cell-date">{formatDate(entry.modified)}</span>
              </button>
            {/each}
          </div>
        </section>
      {:else}
        <section class="grid-view">
          {#if visibleEntries.length===0}<div class="empty-state"><div class="empty-icon">⌕</div><b>Aucun élément</b><span>Ce dossier ne contient aucun résultat.</span></div>{/if}
          {#each visibleEntries as entry (entry.path)}
            <button class="grid-card" class:selected={selected===entry.path} onclick={()=>selected=entry.path} ondblclick={()=>entry.isDir&&navigate(entry.path)}>
              <div class="grid-card-icon" class:folder={entry.isDir}>{entry.isDir?"▰":fileGlyph(entry.name)}</div>
              <span class="grid-card-name">{entry.name}</span><small>{entry.isDir?"Dossier":formatSize(entry.size)}</small>
            </button>
          {/each}
        </section>
      {/if}
      <footer class="statusbar"><span>{visibleEntries.length} élément(s) affiché(s)</span><span>{selectedEntry?selectedEntry.name:"Aucune sélection"}</span><span class="status-spacer"></span><span>{view==="list"?"Vue détaillée":"Vue en grille"}</span></footer>
    </main>

    {#if detailsOpen}
      <aside class="details-sidebar">
        <div class="pane-heading"><span>INSPECTEUR</span><button class="subtle-button" onclick={()=>detailsOpen=false} title="Masquer">›</button></div>
        {#if selectedEntry}
          <div class="inspector-content">
            <div class="preview-tile" class:folder={selectedEntry.isDir}>{selectedEntry.isDir?"▰":fileGlyph(selectedEntry.name)}</div>
            <div class="inspector-name">{selectedEntry.name}</div>
            <div class="inspector-kind">{selectedEntry.isDir?"Dossier":fileType(selectedEntry.name)}</div>
            <div class="inspector-divider"></div>
            <div class="detail-group"><label>EMPLACEMENT</label><p>{selectedEntry.path}</p></div>
            <div class="detail-group"><label>TYPE</label><p>{selectedEntry.isDir?"Dossier":fileType(selectedEntry.name)}</p></div>
            <div class="detail-group"><label>TAILLE</label><p>{formatSize(selectedEntry.size)}</p></div>
            <div class="detail-group"><label>MODIFICATION</label><p>{formatDate(selectedEntry.modified)}</p></div>
            <div class="detail-group"><label>ATTRIBUT</label><p>{selectedEntry.isHidden?"Masqué":"Standard"}</p></div>
            {#if selectedEntry.isDir}<button class="open-folder-button" onclick={()=>navigate(selectedEntry.path)}>Ouvrir le dossier <span>→</span></button>{/if}
          </div>
        {:else}
          <div class="inspector-empty"><div>⌁</div><b>Aucun élément sélectionné</b><span>Sélectionne un fichier ou un dossier pour afficher ses informations.</span></div>
        {/if}
        <div class="inspector-footer">INFORMATIONS LOCALES</div>
      </aside>
    {/if}
  </div>

  {#if settingsOpen}
    <div class="settings-backdrop" onclick={()=>settingsOpen=false}></div>
    <section class="settings-panel">
      <div class="settings-title"><div><div class="eyebrow">ESPACE DE TRAVAIL</div><h2>Personnalisation</h2></div><button class="subtle-button" onclick={()=>settingsOpen=false}>×</button></div>
      <div class="settings-section"><label>PRÉRÉGLAGES</label><div class="preset-grid">{#each presets as preset}<button class="preset-card" onclick={()=>applyPreset(preset.id)}><b>{preset.name}</b><span>{preset.id==="power"?"Tous les panneaux et informations":preset.id==="minimal"?"Interface épurée":preset.id==="visual"?"Vignettes et navigation":"Vue dense pour les projets"}</span></button>{/each}</div></div>
      <div class="settings-section"><label>PANNEAUX</label><button class="setting-row" onclick={()=>treeOpen=!treeOpen}><span>Arborescence latérale</span><span class:toggle-on={treeOpen} class="toggle">{treeOpen?"ACTIF":"INACTIF"}</span></button><button class="setting-row" onclick={()=>detailsOpen=!detailsOpen}><span>Inspecteur de fichiers</span><span class:toggle-on={detailsOpen} class="toggle">{detailsOpen?"ACTIF":"INACTIF"}</span></button></div>
      <div class="settings-section"><label>APPARENCE</label><button class="setting-row" onclick={()=>compact=!compact}><span>Densité compacte</span><span class:toggle-on={compact} class="toggle">{compact?"ACTIF":"INACTIF"}</span></button><div class="setting-row"><span>Couleur d'accent</span><div class="accent-options"><button class:chosen={accent==="blue"} class="accent blue" onclick={()=>accent="blue"}></button><button class:chosen={accent==="violet"} class="accent violet" onclick={()=>accent="violet"}></button><button class:chosen={accent==="green"} class="accent green" onclick={()=>accent="green"}></button><button class:chosen={accent==="amber"} class="accent amber" onclick={()=>accent="amber"}></button></div></div></div>
      <div class="settings-note">Les préférences sont enregistrées automatiquement sur cet appareil.</div>
    </section>
  {/if}
</div>

{#snippet TreeBranch(child:Entry,level:number)}
  <div class="tree-item nested" style:--depth={level}>
    <div class="tree-row" class:current={currentPath.toLowerCase()===child.path.toLowerCase()}>
      <button class="tree-chevron" onclick={()=>toggleFolder(child)}>{expanded.has(child.path)?"⌄":"›"}</button>
      <button class="tree-entry" onclick={()=>navigate(child.path)}><span class="folder-mini">▰</span><span>{child.name}</span></button>
    </div>
    {#if expanded.has(child.path)}
      {#if loading.has(child.path)}<div class="tree-loading">Lecture…</div>{:else}
        {#each (children.get(child.path)||[]).filter(x=>x.isDir&&matches(x)) as nested (nested.path)}
          {@render TreeBranch(nested,level+1)}
        {/each}
      {/if}
    {/if}
  </div>
{/snippet}

<script lang="ts">
  function fileType(name:string){const ext=name.split(".").pop()?.toLowerCase()||"";const types:Record<string,string>={exe:"Application",msi:"Installateur",pdf:"Document PDF",txt:"Fichier texte",md:"Markdown",docx:"Document Word",xlsx:"Classeur Excel",pptx:"Présentation",png:"Image PNG",jpg:"Image JPEG",jpeg:"Image JPEG",webp:"Image WebP",svg:"Image vectorielle",mp4:"Vidéo",mkv:"Vidéo",mp3:"Audio",wav:"Audio",zip:"Archive ZIP",rar:"Archive RAR",7z:"Archive 7-Zip",rs:"Code Rust",py:"Script Python",js:"JavaScript",ts:"TypeScript",json:"Fichier JSON",toml:"Configuration"};return types[ext]||((ext.toUpperCase()||"Fichier")+" · Fichier");}
  function fileGlyph(name:string){const ext=name.split(".").pop()?.toLowerCase()||"";if(["png","jpg","jpeg","webp","svg"].includes(ext))return "▧";if(["mp4","mkv","mov"].includes(ext))return "▷";if(["mp3","wav","flac"].includes(ext))return "♫";if(["zip","rar","7z"].includes(ext))return "▤";if(["rs","py","js","ts","json","toml"].includes(ext))return "⌘";if(["exe","msi"].includes(ext))return "◈";return "▤";}
</script>
