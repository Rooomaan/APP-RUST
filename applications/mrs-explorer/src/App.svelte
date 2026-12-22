<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  type Entry = { name:string; path:string; isDir:boolean; isHidden:boolean; size:number|null; modified:number|null };
  type Directory = { path:string; parent:string|null; entries:Entry[] };
  type SortKey = "name"|"type"|"size"|"modified";
  type Tab = { id:number; path:string; title:string };
  type Density = "comfortable"|"compact"|"dense";

  let currentPath = $state("");
  let entries = $state<Entry[]>([]);
  let drives = $state<string[]>([]);
  let expanded = $state(new Set<string>());
  let children = $state(new Map<string,Entry[]>());
  let loading = $state(new Set<string>());
  let selected = $state("");
  let selectedPaths = $state(new Set<string>());
  let selectionAnchor = $state("");
  let filter = $state("");
  let showHidden = $state(false);
  let error = $state("");
  let busy = $state(false);
  let view = $state<"list"|"grid">("list");
  let sortBy = $state<SortKey>("name");
  let ascending = $state(true);
  let detailsOpen = $state(true);
  let detailsWidth = $state(252);
  let detailsResizing = $state(false);
  let detailsResizeOriginX = 0;
  let detailsResizeOriginWidth = 252;
  let customPresets = $state<{id:string;name:string;tree:boolean;details:boolean;split:boolean;view:"list"|"grid";density:Density;accent:string;treeWidth:number;detailsWidth:number}[]>([]);
  let shortcutsOpen = $state(false);
  let treeOpen = $state(true);
  let splitOpen = $state(false);
  let secondaryPath = $state("");
  let secondaryEntries = $state<Entry[]>([]);
  let secondarySelected = $state("");
  let secondaryBusy = $state(false);
  let secondaryAddress = $state("");
  let treeWidth = $state(238);
  let treeResizing = $state(false);
  let resizeOriginX = 0;
  let resizeOriginWidth = 238;
  let settingsOpen = $state(false);
  let density = $state<Density>("compact");
  let accent = $state("blue");
  let tabs = $state<Tab[]>([]);
  let activeTab = $state(1);
  let nextTabId = $state(2);
  let history = $state<string[]>([]);
  let historyIndex = $state(-1);
  let favorites = $state<string[]>([]);
  let addressEditing = $state(false);
  let addressDraft = $state("");
  let selectedEntry = $derived(entries.find(e=>e.path===selected)??null);
  let visibleEntries = $derived(entries.filter(matches).sort(compareEntries));
  let visibleSecondaryEntries = $derived(secondaryEntries.filter(matches).sort(compareEntries));
  let secondarySelectedEntry = $derived(secondaryEntries.find(e=>e.path===secondarySelected)??null);
  let foldersCount = $derived(entries.filter(e=>e.isDir).length);
  let filesCount = $derived(entries.filter(e=>!e.isDir).length);
  let crumbs = $derived(currentPath.split(/[\\/]/).filter(Boolean));
  let selectedCount = $derived(selectedPaths.size);

  const presets = [
    {id:"power",name:"Power user",description:"Densité maximale, arborescence et inspecteur.",tree:true,details:true,view:"list" as const,density:"dense" as Density,hidden:true},
    {id:"minimal",name:"Minimal",description:"Une zone de travail sans distraction.",tree:false,details:false,view:"list" as const,density:"comfortable" as Density,hidden:false},
    {id:"visual",name:"Visuel",description:"Grandes vignettes et navigation simple.",tree:true,details:false,view:"grid" as const,density:"comfortable" as Density,hidden:false},
    {id:"developer",name:"Développeur",description:"Arborescence compacte et fichiers cachés.",tree:true,details:true,view:"list" as const,density:"compact" as Density,hidden:true}
  ];

  async function readDirectory(path:string):Promise<Entry[]> {
    const result=await invoke<Directory>("list_directory",{path,showHidden});
    return result.entries;
  }
  async function navigate(path:string,addHistory=true) {
    const target=path.trim();
    if(!target)return;
    busy=true;error="";
    try {
      const result=await invoke<Directory>("list_directory",{path:target,showHidden});
      currentPath=result.path;entries=result.entries;selected="";selectedPaths=new Set();selectionAnchor="";
      if(addHistory) {
        const next=history.slice(0,historyIndex+1);
        if(next[next.length-1]!==result.path)next.push(result.path);
        history=next;historyIndex=next.length-1;
      }
      tabs=tabs.map(t=>t.id===activeTab?{...t,path:result.path,title:folderName(result.path)}:t);
      if(!tabs.some(t=>t.id===activeTab))tabs=[...tabs,{id:activeTab,path:result.path,title:folderName(result.path)}];
      addressEditing=false;
    } catch(e){error=String(e);}
    finally{busy=false;}
  }
  async function navigateSecondary(path:string){
    const target=path.trim();if(!target)return;
    secondaryBusy=true;
    try{const result=await invoke<Directory>("list_directory",{path:target,showHidden});secondaryPath=result.path;secondaryAddress=result.path;secondaryEntries=result.entries;secondarySelected="";}
    catch(e){error="Panneau secondaire : "+String(e);}
    finally{secondaryBusy=false;}
  }
  async function toggleSplitPane(){
    if(splitOpen){splitOpen=false;return;}
    splitOpen=true;
    await navigateSecondary(secondaryPath||currentPath);
  }
  function openInOtherPane(entry:Entry){if(entry.isDir)navigateSecondary(entry.path);}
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
    if(!currentPath)return;
    const open=[...expanded];
    children=new Map();
    await navigate(currentPath,false);
    for(const path of open){
      try{children=new Map([...children,[path,await readDirectory(path)]]);}catch{}
    }
  }
  function matches(e:Entry){return !filter||e.name.toLocaleLowerCase().includes(filter.toLocaleLowerCase());}
  function selectEntry(entry:Entry,event?:MouseEvent){
    const visible=visibleEntries;
    if(event?.shiftKey&&selectionAnchor){
      const a=visible.findIndex(x=>x.path===selectionAnchor), b=visible.findIndex(x=>x.path===entry.path);
      if(a>=0&&b>=0){
        const lo=Math.min(a,b),hi=Math.max(a,b);
        selectedPaths=new Set(visible.slice(lo,hi+1).map(x=>x.path));
      }else selectedPaths=new Set([entry.path]);
    }else if(event&&(event.ctrlKey||event.metaKey)){
      const next=new Set(selectedPaths);
      if(next.has(entry.path))next.delete(entry.path);else next.add(entry.path);
      selectedPaths=next;selectionAnchor=entry.path;
    }else{
      selectedPaths=new Set([entry.path]);selectionAnchor=entry.path;
    }
    selected=entry.path;
  }
  function selectAll(){selectedPaths=new Set(visibleEntries.map(e=>e.path));selected=visibleEntries.at(-1)?.path??"";}
  async function copySelectedPaths(){
    const paths=visibleEntries.filter(e=>selectedPaths.has(e.path)).map(e=>e.path);
    if(paths.length)await navigator.clipboard?.writeText(paths.join("\n"));
  }
  function moveSelection(delta:number,extend=false){
    if(!visibleEntries.length)return;
    const index=visibleEntries.findIndex(e=>e.path===selected);
    const next=Math.max(0,Math.min(visibleEntries.length-1,index<0?0:index+delta));
    const entry=visibleEntries[next];
    selectEntry(entry,extend?({shiftKey:true} as MouseEvent):undefined);
    document.querySelector<HTMLElement>('[data-path="'+CSS.escape(entry.path)+'"]')?.scrollIntoView({block:"nearest"});
  }
  function compareEntries(a:Entry,b:Entry){
    if(a.isDir!==b.isDir)return a.isDir?-1:1;
    let n=0;
    if(sortBy==="name")n=a.name.localeCompare(b.name,undefined,{numeric:true,sensitivity:"base"});
    if(sortBy==="type")n=(a.isDir?"folder":a.name.split(".").pop()||"file").localeCompare(b.isDir?"folder":b.name.split(".").pop()||"file");
    if(sortBy==="size")n=(a.size??-1)-(b.size??-1);
    if(sortBy==="modified")n=(a.modified??0)-(b.modified??0);
    return ascending?n:-n;
  }
  function folderName(path:string){const parts=path.split(/[\\/]/).filter(Boolean);return parts.at(-1)||path||"Ce PC";}
  function formatSize(size:number|null){if(size===null)return "—";if(size<1024)return size+" o";if(size<1048576)return (size/1024).toFixed(1)+" Ko";if(size<1073741824)return (size/1048576).toFixed(1)+" Mo";return (size/1073741824).toFixed(2)+" Go";}
  function formatDate(ts:number|null){return ts?new Date(ts*1000).toLocaleString("fr-FR",{dateStyle:"short",timeStyle:"short"}):"—";}
  function goBack(){if(historyIndex>0){historyIndex--;navigate(history[historyIndex],false);}}
  function goForward(){if(historyIndex<history.length-1){historyIndex++;navigate(history[historyIndex],false);}}
  function goUp(){const p=currentPath.replace(/[\\/]+$/,"");const i=Math.max(p.lastIndexOf("\\"),p.lastIndexOf("/"));if(i>=0)navigate(p.slice(0,i+1));}
  function openTab(path=currentPath){
    const id=nextTabId++;tabs=[...tabs,{id,path,title:folderName(path)}];activeTab=id;if(path)navigate(path,false);
  }
  function switchTab(tab:Tab){activeTab=tab.id;navigate(tab.path,false);}
  function closeTab(id:number){
    if(tabs.length===1)return;
    const index=tabs.findIndex(t=>t.id===id);
    const next=tabs.filter(t=>t.id!==id);tabs=next;
    if(activeTab===id)switchTab(next[Math.max(0,index-1)]);
  }
  function applyPreset(id:string){
    const p=presets.find(x=>x.id===id)??customPresets.find(x=>x.id===id);if(!p)return;
    treeOpen=p.tree;detailsOpen=p.details;view=p.view;density=p.density;
    if("accent" in p)accent=p.accent;
    if("treeWidth" in p)treeWidth=p.treeWidth;
    if("detailsWidth" in p)detailsWidth=p.detailsWidth;
    if("split" in p)splitOpen=p.split;
    if("hidden" in p)showHidden=p.hidden;
    settingsOpen=false;refresh();
  }
  function savePreset(){
    const name=prompt("Nom de cette disposition :")?.trim();if(!name)return;
    const preset={id:"custom-"+Date.now(),name,tree:treeOpen,details:detailsOpen,split:splitOpen,view,density,accent,treeWidth,detailsWidth};
    customPresets=[...customPresets,preset];
  }
  function startDetailsResize(e:PointerEvent){e.preventDefault();detailsResizing=true;detailsResizeOriginX=e.clientX;detailsResizeOriginWidth=detailsWidth;}
  function resizeDetails(e:PointerEvent){if(!detailsResizing)return;detailsWidth=Math.max(190,Math.min(420,detailsResizeOriginWidth+detailsResizeOriginX-e.clientX));}
  function stopDetailsResize(){detailsResizing=false;}
  function onAuxClick(e:MouseEvent){
    if(e.button===3){e.preventDefault();goBack();}
    else if(e.button===4){e.preventDefault();goForward();}
  }
  function focusSearch(){document.getElementById("search-input")?.focus();}
  function onKeydown(e:KeyboardEvent){
    const target=e.target;
    const typing=target instanceof HTMLInputElement||target instanceof HTMLTextAreaElement||target instanceof HTMLSelectElement;
    const mod=e.ctrlKey||e.metaKey;
    const key=e.key.toLowerCase();
    if(mod&&key==="l"){e.preventDefault();addressEditing=true;addressDraft=currentPath;requestAnimationFrame(()=>document.getElementById("address-input")?.focus());return;}
    if(mod&&key==="r"||e.key==="F5"){e.preventDefault();refresh();return;}
    if(mod&&key==="t"){e.preventDefault();openTab();return;}
    if(mod&&e.shiftKey&&key==="p"){e.preventDefault();toggleSplitPane();return;}
    if(mod&&key==="w"){e.preventDefault();closeTab(activeTab);return;}
    if(mod&&key==="e"||mod&&key==="f"||e.key==="F3"){e.preventDefault();focusSearch();return;}
    if(mod&&e.key==="Tab"){e.preventDefault();const i=tabs.findIndex(t=>t.id===activeTab);const step=e.shiftKey?-1:1;switchTab(tabs[(i+step+tabs.length)%tabs.length]);return;}
    if(mod&&/^[1-9]$/.test(e.key)){const tab=tabs[Number(e.key)-1];if(tab){e.preventDefault();switchTab(tab);}return;}
    if(e.altKey&&e.key==="ArrowLeft"){e.preventDefault();goBack();return;}
    if(e.altKey&&e.key==="ArrowRight"){e.preventDefault();goForward();return;}
    if(e.altKey&&e.key==="ArrowUp"){e.preventDefault();goUp();return;}
    if(e.key==="Backspace"&&!typing){e.preventDefault();goUp();return;}
    if(e.key==="Escape"){filter="";settingsOpen=false;shortcutsOpen=false;addressEditing=false;selected="";selectedPaths=new Set();return;}
    if(e.key==="/"&&!typing){e.preventDefault();focusSearch();return;}
    if(typing)return;
    if(e.key==="ArrowDown"){e.preventDefault();moveSelection(1,e.shiftKey);return;}
    if(e.key==="ArrowUp"){e.preventDefault();moveSelection(-1,e.shiftKey);return;}
    if(mod&&key==="a"){e.preventDefault();selectAll();return;}
    if(mod&&key==="c"){e.preventDefault();copySelectedPaths();return;}
    if(e.key==="Enter"&&selectedEntry?.isDir){e.preventDefault();navigate(selectedEntry.path);return;}
    if(e.key==="Home"&&visibleEntries.length){e.preventDefault();selectEntry(visibleEntries[0]);return;}
    if(e.key==="End"&&visibleEntries.length){e.preventDefault();selectEntry(visibleEntries.at(-1)!);return;}
    if(e.key==="Delete"&&selectedCount){e.preventDefault();error="La suppression sera disponible avec le moteur d'opérations de fichiers.";}
  }
  function toggleSort(key:SortKey){if(sortBy===key)ascending=!ascending;else{sortBy=key;ascending=true;}}
  function startTreeResize(e:PointerEvent){e.preventDefault();treeResizing=true;resizeOriginX=e.clientX;resizeOriginWidth=treeWidth;}
  function resizeTree(e:PointerEvent){if(!treeResizing)return;treeWidth=Math.max(180,Math.min(420,resizeOriginWidth+e.clientX-resizeOriginX));}
  function stopTreeResize(){treeResizing=false;}
  function collapseTree(){expanded=new Set();}
  async function expandCurrentBranch(){
    const separator=currentPath.includes("\\")?"\\":"/";
    const parts=currentPath.split(/[\\/]/).filter(Boolean);
    let path="";
    for(const part of parts){
      path=path?path.replace(/[\\/]+$/,"")+separator+part:part+separator;
      if(!expanded.has(path)){
        expanded=new Set([...expanded,path]);
        if(!children.has(path)){try{children=new Map([...children,[path,await readDirectory(path)]]);}catch{}}
      }
    }
  }
  function toggleFavorite(path=currentPath){
    if(!path)return;
    favorites=favorites.includes(path)?favorites.filter(p=>p!==path):[...favorites,path];
  }
  function isFavorite(path:string){return favorites.includes(path);}
  async function init(){
    try{
      const saved=localStorage.getItem("mrs-explorer-settings");
      if(saved){
        const s=JSON.parse(saved);
        treeOpen=s.treeOpen??true;detailsOpen=s.detailsOpen??true;view=s.view??"list";
        density=s.density??(s.compact?"compact":"comfortable");accent=s.accent??"blue";
        showHidden=s.showHidden??false;favorites=s.favorites??[];treeWidth=Math.max(180,Math.min(420,s.treeWidth??238));detailsWidth=Math.max(190,Math.min(420,s.detailsWidth??252));customPresets=s.customPresets??[];
      }
    }catch{}
    try{
      drives=await invoke<string[]>("get_drives");
      if(drives.length){tabs=[{id:1,path:drives[0],title:folderName(drives[0])}];await navigate(drives[0]);}
    }catch(e){error=String(e);}
  }
  $effect(()=>{
    localStorage.setItem("mrs-explorer-settings",JSON.stringify({treeOpen,treeWidth,detailsOpen,detailsWidth,view,density,accent,showHidden,favorites,customPresets}));
  });
  function onKeydown(e:KeyboardEvent){
    const target=e.target;
    const typing=target instanceof HTMLInputElement||target instanceof HTMLTextAreaElement;
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="l"){e.preventDefault();addressEditing=true;addressDraft=currentPath;requestAnimationFrame(()=>document.getElementById("address-input")?.focus());}
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="r"){e.preventDefault();refresh();}
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="t"){e.preventDefault();openTab();}
    if((e.ctrlKey||e.metaKey)&&e.shiftKey&&e.key.toLowerCase()==="p"){e.preventDefault();toggleSplitPane();}
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="w"){e.preventDefault();closeTab(activeTab);}
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="f"){e.preventDefault();document.getElementById("search-input")?.focus();}
    if(e.altKey&&e.key==="ArrowLeft"){e.preventDefault();goBack();}
    if(e.altKey&&e.key==="ArrowRight"){e.preventDefault();goForward();}
    if(e.key==="Backspace"&&!typing){e.preventDefault();goUp();}
    if(e.key==="Escape"){filter="";settingsOpen=false;addressEditing=false;selected="";selectedPaths=new Set();}
    if(e.key==="/"&&!typing){e.preventDefault();document.getElementById("search-input")?.focus();}
    if(!typing&&e.key==="ArrowDown"){e.preventDefault();moveSelection(1,e.shiftKey);}
    if(!typing&&e.key==="ArrowUp"){e.preventDefault();moveSelection(-1,e.shiftKey);}
    if(!typing&&(e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="a"){e.preventDefault();selectAll();}
    if(!typing&&(e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="c"){e.preventDefault();copySelectedPaths();}
    if(e.key==="Enter"&&!typing&&selectedEntry?.isDir)navigate(selectedEntry.path);
  }
  function fileType(name:string){
    const ext=name.split(".").pop()?.toLowerCase()||"";
    const types:Record<string,string>={exe:"Application",msi:"Installateur",pdf:"Document PDF",txt:"Fichier texte",md:"Markdown",docx:"Document Word",xlsx:"Classeur Excel",pptx:"Présentation",png:"Image PNG",jpg:"Image JPEG",jpeg:"Image JPEG",webp:"Image WebP",svg:"Image vectorielle",mp4:"Vidéo",mkv:"Vidéo",mp3:"Audio",wav:"Audio",zip:"Archive ZIP",rar:"Archive RAR","7z":"Archive 7-Zip",rs:"Code Rust",py:"Script Python",js:"JavaScript",ts:"TypeScript",json:"Fichier JSON",toml:"Configuration"};
    return types[ext]||((ext.toUpperCase()||"Fichier")+" · Fichier");
  }
  function fileGlyph(name:string){
    const ext=name.split(".").pop()?.toLowerCase()||"";
    if(["png","jpg","jpeg","webp","svg"].includes(ext))return "▧";
    if(["mp4","mkv","mov"].includes(ext))return "▷";
    if(["mp3","wav","flac"].includes(ext))return "♫";
    if(["zip","rar","7z"].includes(ext))return "▤";
    if(["rs","py","js","ts","json","toml"].includes(ext))return "⌘";
    if(["exe","msi"].includes(ext))return "◈";
    return "▤";
  }
</script>

<svelte:head><title>MRS Explorer</title><meta name="theme-color" content="#10141b"/></svelte:head>
<svelte:window onkeydown={onKeydown} onauxclick={onAuxClick} onpointermove={(e)=>{resizeTree(e);resizeDetails(e);}} onpointerup={()=>{stopTreeResize();stopDetailsResize();}}/>

<div class="app-shell" data-accent={accent} data-density={density}>
  <header class="appbar">
    <div class="brand"><div class="brand-symbol">M</div><div class="brand-copy"><b>MRS <span>Explorer</span></b><small>WORKSPACE / LOCAL FILE SYSTEM</small></div></div>
    <div class="appbar-center"><span class="connection-dot"></span>SESSION LOCALE <span class="appbar-separator">/</span> {drives.length} LECTEUR(S)</div>
    <div class="appbar-actions">
      <button class="tool-button" class:active={treeOpen} title="Arborescence" onclick={()=>treeOpen=!treeOpen}>▥</button>
      <button class="tool-button" class:active={splitOpen} title="Double panneau · Ctrl+Maj+P" onclick={toggleSplitPane}>◫</button>
      <button class="tool-button" class:active={detailsOpen} title="Inspecteur" onclick={()=>detailsOpen=!detailsOpen}>▤</button>
      <button class="tool-button" class:active={settingsOpen} title="Personnaliser" onclick={()=>settingsOpen=!settingsOpen}>⚙</button>
      <button class="tool-button" class:active={shortcutsOpen} title="Raccourcis clavier" onclick={()=>shortcutsOpen=!shortcutsOpen}>⌨</button>
    </div>
  </header>

  <div class="tabbar">
    <div class="tabs">
      {#each tabs as tab (tab.id)}
        <button class:active={activeTab===tab.id} class="tab" onclick={()=>switchTab(tab)}>
          <span class="tab-glyph">▰</span><span class="tab-title">{tab.title||"Nouvel onglet"}</span>
          {#if tabs.length>1}<span class="tab-close" role="button" tabindex="0" onclick={(e)=>{e.stopPropagation();closeTab(tab.id);}} onkeydown={(e)=>e.key==="Enter"&&closeTab(tab.id)}>×</span>{/if}
        </button>
      {/each}
    </div>
    <button class="new-tab" title="Nouvel onglet (Ctrl+T)" onclick={()=>openTab()}>＋</button>
  </div>

  <div class="navigation-bar">
    <div class="nav-controls">
      <button class="round-tool" disabled={historyIndex<=0} onclick={goBack} title="Précédent · Alt + ←">←</button>
      <button class="round-tool" disabled={historyIndex>=history.length-1} onclick={goForward} title="Suivant · Alt + →">→</button>
      <button class="round-tool" onclick={goUp} title="Dossier parent · Retour arrière">↑</button>
      <button class="round-tool" onclick={refresh} title="Actualiser · Ctrl + R">↻</button>
    </div>
    <div class="addressbar">
      <span class="address-icon">⌂</span>
      <input id="address-input" value={addressEditing?addressDraft:currentPath} onfocus={()=>{addressEditing=true;addressDraft=currentPath;}} oninput={(e)=>addressDraft=e.currentTarget.value} onkeydown={(e)=>{if(e.key==="Enter")navigate(addressDraft);if(e.key==="Escape"){addressEditing=false;}}} aria-label="Adresse du dossier" spellcheck="false"/>
      <span class="address-hint">CTRL L</span>
    </div>
    <label class="searchbox"><span>⌕</span><input id="search-input" bind:value={filter} placeholder="Filtrer ce dossier…" /><kbd>/</kbd></label>
  </div>

  <div class="main-layout">
    {#if treeOpen}
      <aside class="tree-sidebar" style="width:{treeWidth}px">
        <div class="pane-heading"><span>EXPLORER</span><div class="tree-heading-actions"><button class="tree-mini-action" onclick={expandCurrentBranch} title="Déployer le chemin actuel">◎</button><button class="tree-mini-action" onclick={collapseTree} title="Réduire toutes les branches">⌄</button><button class="subtle-button" onclick={()=>treeOpen=false} title="Masquer l’arborescence">‹</button></div></div>
        <div class="quick-access">
          <div class="group-label">NAVIGATION</div>
          <button class="place-row" class:current={currentPath===drives[0]} onclick={()=>drives[0]&&navigate(drives[0])}><span class="place-icon">⌂</span><span>Ce PC</span><kbd>PC</kbd></button>
          <div class="group-label section-gap">FAVORIS <button class="tiny-add" onclick={()=>toggleFavorite()} title="Ajouter l'emplacement actuel">＋</button></div>
          {#if favorites.length===0}<div class="tree-empty">Ajoute un dossier avec le bouton ☆ de la barre d'adresse.</div>{:else}
            {#each favorites as path}<button class="place-row favorite-row" onclick={()=>navigate(path)}><span class="place-icon">☆</span><span>{folderName(path)}</span></button>{/each}
          {/if}
          <div class="group-label section-gap">LECTEURS ET DOSSIERS</div>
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
        <div class="sidebar-bottom"><span class="live-dot"></span><span>Accès au système de fichiers</span></div>
      </aside>
      <div class="tree-resize-handle" class:dragging={treeResizing} role="separator" aria-label="Redimensionner l’arborescence" aria-orientation="vertical" onpointerdown={startTreeResize} ondblclick={()=>treeWidth=238}><span></span></div>
    {/if}

    <main class="file-workspace">
      <div class="workspace-heading">
        <div class="heading-left">
          <div class="eyebrow">EMPLACEMENT ACTUEL</div>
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
          <button class="action-button" class:active={isFavorite()} onclick={()=>toggleFavorite()} title="Ajouter ou retirer des favoris">{isFavorite()?"★":"☆"}</button>
          {#if splitOpen&&selectedEntry?.isDir}<button class="action-button" onclick={()=>navigateSecondary(selectedEntry.path)} title="Ouvrir le dossier dans le panneau 2">→ Panneau 2</button>{/if}
          <button class="action-button" class:active={showHidden} onclick={()=>{showHidden=!showHidden;refresh();}} title="Afficher les fichiers masqués">◉ <span>Masqués</span></button>
          <div class="view-switch"><button class:active={view==="list"} onclick={()=>view="list"} title="Liste">☷</button><button class:active={view==="grid"} onclick={()=>view="grid"} title="Grille">▦</button></div>
        </div>
      </div>

      <div class="summary-strip">
        <div class="summary-item"><b>{visibleEntries.length}</b><span>éléments</span></div>{#if selectedCount}<span class="selection-count">{selectedCount} sélectionné(s)</span><button class="clear-selection" onclick={copySelectedPaths}>Copier chemins</button><button class="clear-selection" onclick={()=>{selectedPaths=new Set();selected="";}}>Effacer</button>{/if}<i></i>
        <div class="summary-item"><b>{foldersCount}</b><span>dossiers</span></div><i></i>
        <div class="summary-item"><b>{filesCount}</b><span>fichiers</span></div>
        {#if filter}<span class="filter-state">Filtre actif : {filter}</span>{/if}
        {#if busy}<span class="loading-label"><span class="spinner"></span>Lecture…</span>{/if}
      </div>

      {#if error}<div class="error-banner"><span>!</span><div><b>Impossible d'ouvrir cet emplacement</b><small>{error}</small></div><button onclick={()=>error=""}>×</button></div>{/if}

      {#if view==="list"}
        <section class="list-view">
          <div class="table-head">
            <button class="col-name" onclick={()=>toggleSort("name")}>NOM <span>{sortBy==="name"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-type" onclick={()=>toggleSort("type")}>TYPE <span>{sortBy==="type"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-size" onclick={()=>toggleSort("size")}>TAILLE <span>{sortBy==="size"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-date" onclick={()=>toggleSort("modified")}>MODIFICATION <span>{sortBy==="modified"?(ascending?"↑":"↓"):"↕"}</span></button>
          </div>
          <div class="file-scroll">
            {#if visibleEntries.length===0}<div class="empty-state"><div class="empty-icon">⌕</div><b>{filter?"Aucun résultat":"Dossier vide"}</b><span>{filter?"Modifie ton filtre pour afficher des éléments.":"Aucun élément dans cet emplacement."}</span></div>{/if}
            {#each visibleEntries as entry (entry.path)}
              <button class="file-row" class:selected={selectedPaths.has(entry.path)} data-path={entry.path} onclick={(e)=>selectEntry(entry,e)} ondblclick={()=>entry.isDir&&navigate(entry.path)} oncontextmenu={(e)=>{e.preventDefault();selectEntry(entry,e);}}>
                <span class="file-cell-name"><span class="file-type-icon" class:folder={entry.isDir}>{entry.isDir?"▰":fileGlyph(entry.name)}</span><span class="file-label">{entry.name}</span>{#if entry.isHidden}<span class="hidden-tag">MASQUÉ</span>{/if}</span>
                <span class="file-cell-type">{entry.isDir?"Dossier":fileType(entry.name)}</span><span class="file-cell-size">{formatSize(entry.size)}</span><span class="file-cell-date">{formatDate(entry.modified)}</span>
              </button>
            {/each}
          </div>
        </section>
      {:else}
        <section class="grid-view">
          {#if visibleEntries.length===0}<div class="empty-state"><div class="empty-icon">⌕</div><b>Aucun élément</b><span>Ce dossier ne contient aucun résultat.</span></div>{/if}
          {#each visibleEntries as entry (entry.path)}
            <button class="grid-card" class:selected={selectedPaths.has(entry.path)} data-path={entry.path} onclick={(e)=>selectEntry(entry,e)} ondblclick={()=>entry.isDir&&navigate(entry.path)}>
              <div class="grid-card-icon" class:folder={entry.isDir}>{entry.isDir?"▰":fileGlyph(entry.name)}</div><span class="grid-card-name">{entry.name}</span><small>{entry.isDir?"Dossier":formatSize(entry.size)}</small>
            </button>
          {/each}
        </section>
      {/if}
      <footer class="statusbar"><span>{visibleEntries.length} élément(s)</span><span>{selectedCount?selectedCount+" sélection(s) · "+(selectedEntry?.name??""):"Aucune sélection"}</span><span class="status-spacer"></span><span>{density==="dense"?"Dense":density==="compact"?"Compact":"Confortable"}</span><span>{view==="list"?"Liste":"Grille"}</span></footer>
    </main>

    {#if splitOpen}
      <section class="secondary-workspace">
        <div class="secondary-heading">
          <div class="secondary-title"><span class="secondary-indicator"></span><b>PANNEAU 2</b><small>{secondaryBusy?"CHARGEMENT":visibleSecondaryEntries.length+" ÉLÉMENTS"}</small></div>
          <div class="secondary-actions"><button title="Dossier parent" onclick={()=>{const p=secondaryPath.replace(/[\\/]+$/,"");const i=Math.max(p.lastIndexOf("\\"),p.lastIndexOf("/"));if(i>=0)navigateSecondary(p.slice(0,i+1));}}>↑</button><button title="Actualiser" onclick={()=>navigateSecondary(secondaryPath)}>↻</button><button title="Fermer le panneau" onclick={()=>splitOpen=false}>×</button></div>
        </div>
        <div class="secondary-address"><input aria-label="Chemin du panneau secondaire" bind:value={secondaryAddress} onkeydown={(e)=>e.key==="Enter"&&navigateSecondary(secondaryAddress)} spellcheck="false"/><button onclick={()=>navigateSecondary(secondaryAddress)}>Ouvrir</button></div>
        <div class="secondary-current">{folderName(secondaryPath)}</div>
        <div class="secondary-list">
          {#if secondaryBusy}<div class="secondary-empty">Lecture du dossier…</div>
          {:else if visibleSecondaryEntries.length===0}<div class="secondary-empty">Aucun élément</div>
          {:else}
            {#each visibleSecondaryEntries as entry (entry.path)}
              <button class="secondary-entry" class:chosen={secondarySelected===entry.path} onclick={()=>secondarySelected=entry.path} ondblclick={()=>entry.isDir&&navigateSecondary(entry.path)} oncontextmenu={(e)=>{e.preventDefault();if(entry.isDir)openInOtherPane(entry);}}>
                <span class:folder={entry.isDir}>{entry.isDir?"▰":fileGlyph(entry.name)}</span><span>{entry.name}</span><small>{entry.isDir?"DOSSIER":formatSize(entry.size)}</small>
              </button>
            {/each}
          {/if}
        </div>
        <div class="secondary-footer"><span>{secondarySelectedEntry?.name??"Aucune sélection"}</span><button disabled={!secondarySelectedEntry?.isDir} onclick={()=>secondarySelectedEntry&&navigate(secondarySelectedEntry.path)} title="Ouvrir dans le panneau principal">← Ouvrir à gauche</button></div>
      </section>
    {/if}

    {#if detailsOpen}
      <div class="details-resize-handle" class:dragging={detailsResizing} role="separator" aria-label="Redimensionner l’inspecteur" aria-orientation="vertical" onpointerdown={startDetailsResize} ondblclick={()=>detailsWidth=252}></div>
      <aside class="details-sidebar" style="width:{detailsWidth}px">
        <div class="pane-heading"><span>INSPECTEUR</span><button class="subtle-button" onclick={()=>detailsOpen=false}>›</button></div>
        {#if selectedEntry}
          <div class="inspector-content">
            <div class="preview-tile" class:folder={selectedEntry.isDir}>{selectedEntry.isDir?"▰":fileGlyph(selectedEntry.name)}</div>
            <div class="inspector-name">{selectedEntry.name}</div><div class="inspector-kind">{selectedEntry.isDir?"Dossier":fileType(selectedEntry.name)}</div>
            <div class="inspector-divider"></div>
            <div class="detail-group"><label>EMPLACEMENT</label><p>{selectedEntry.path}</p></div>
            <div class="detail-group"><label>TYPE</label><p>{selectedEntry.isDir?"Dossier":fileType(selectedEntry.name)}</p></div>
            <div class="detail-group"><label>TAILLE</label><p>{formatSize(selectedEntry.size)}</p></div>
            <div class="detail-group"><label>MODIFICATION</label><p>{formatDate(selectedEntry.modified)}</p></div>
            <div class="detail-group"><label>ATTRIBUT</label><p>{selectedEntry.isHidden?"Masqué":"Standard"}</p></div>
            {#if selectedEntry.isDir}<button class="open-folder-button" onclick={()=>navigate(selectedEntry.path)}>Ouvrir le dossier <span>→</span></button>{/if}
            <button class="copy-path-button" onclick={()=>navigator.clipboard?.writeText(selectedEntry.path)}>Copier le chemin</button>
          </div>
        {:else}
          <div class="inspector-empty"><div>⌁</div><b>Aucun élément sélectionné</b><span>Sélectionne un élément pour consulter ses propriétés.</span></div>
        {/if}
        <div class="inspector-footer">PROPRIÉTÉS DU SYSTÈME</div>
      </aside>
    {/if}
  </div>

  {#if shortcutsOpen}
    <div class="settings-backdrop" onclick={()=>shortcutsOpen=false}></div>
    <section class="settings-panel shortcut-panel">
      <div class="settings-title"><div><div class="eyebrow">PRODUCTIVITÉ</div><h2>Raccourcis clavier</h2></div><button class="subtle-button" onclick={()=>shortcutsOpen=false}>×</button></div>
      <div class="shortcut-list">
        {#each [["Alt + ←","Précédent"],["Alt + →","Suivant"],["Alt + ↑","Dossier parent"],["Bouton souris arrière","Précédent"],["Bouton souris avant","Suivant"],["Ctrl + L","Barre d’adresse"],["Ctrl + E / Ctrl + F / F3","Recherche dans le dossier"],["F5 / Ctrl + R","Actualiser"],["Ctrl + T","Nouvel onglet"],["Ctrl + W","Fermer l’onglet"],["Ctrl + Tab","Onglet suivant"],["Ctrl + Maj + Tab","Onglet précédent"],["Ctrl + 1 à 9","Activer un onglet"],["Ctrl + Maj + P","Double panneau"],["Ctrl + A","Tout sélectionner"],["Ctrl + C","Copier les chemins sélectionnés"],["↑ / ↓","Déplacer la sélection"],["Maj + ↑ / ↓","Étendre la sélection"],["Entrée","Ouvrir le dossier sélectionné"],["Échap","Effacer / fermer"] ] as item}
          <div class="shortcut-row"><kbd>{item[0]}</kbd><span>{item[1]}</span></div>
        {/each}
      </div>
      <div class="settings-note">Les commandes de gestion de fichiers (renommer, supprimer, copier/coller les fichiers) seront activées avec le moteur d’opérations.</div>
    </section>
  {/if}
  {#if settingsOpen}
    <div class="settings-backdrop" onclick={()=>settingsOpen=false}></div>
    <section class="settings-panel">
      <div class="settings-title"><div><div class="eyebrow">ESPACE DE TRAVAIL</div><h2>Personnalisation</h2></div><button class="subtle-button" onclick={()=>settingsOpen=false}>×</button></div>
      <div class="settings-section"><label>PRÉRÉGLAGES DE DISPOSITION</label><div class="preset-grid">{#each presets as preset}<button class="preset-card" onclick={()=>applyPreset(preset.id)}><b>{preset.name}</b><span>{preset.description}</span></button>{/each}</div></div>
      <div class="settings-section"><label>DISPOSITIONS PERSONNALISÉES</label><button class="setting-row" onclick={savePreset}><span>Enregistrer la disposition actuelle</span><span class="toggle toggle-on">＋ AJOUTER</span></button>{#each customPresets as preset}<button class="setting-row" onclick={()=>applyPreset(preset.id)}><span>{preset.name}</span><span class="toggle">CHARGER</span></button>{/each}</div>
      <div class="settings-section"><label>PANNEAUX</label><button class="setting-row" onclick={()=>treeOpen=!treeOpen}><span>Arborescence</span><span class:toggle-on={treeOpen} class="toggle">{treeOpen?"VISIBLE":"MASQUÉ"}</span></button><button class="setting-row" onclick={()=>detailsOpen=!detailsOpen}><span>Inspecteur</span><span class:toggle-on={detailsOpen} class="toggle">{detailsOpen?"VISIBLE":"MASQUÉ"}</span></button><button class="setting-row" onclick={toggleSplitPane}><span>Double panneau</span><span class:toggle-on={splitOpen} class="toggle">{splitOpen?"VISIBLE":"MASQUÉ"}</span></button></div>
      <div class="settings-section"><label>DENSITÉ</label><div class="segmented">{#each ["comfortable","compact","dense"] as d}<button class:active={density===d} onclick={()=>density=d as Density}>{d==="comfortable"?"Aérée":d==="compact"?"Compacte":"Dense"}</button>{/each}</div></div>
      <div class="settings-section"><label>COULEUR D'ACCENT</label><div class="accent-options">{#each ["blue","violet","green","amber"] as color}<button class:chosen={accent===color} class="accent" class:blue={color==="blue"} class:violet={color==="violet"} class:green={color==="green"} class:amber={color==="amber"} onclick={()=>accent=color} aria-label={color}></button>{/each}</div></div>
      <div class="settings-note">Les préférences sont enregistrées automatiquement sur cet ordinateur.</div>
    </section>
  {/if}
</div>

{#snippet TreeBranch(child:Entry,level:number)}
  <div class="tree-item nested" style="--depth:{level}">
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
