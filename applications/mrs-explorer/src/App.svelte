<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";

  type Entry = { name:string; path:string; isDir:boolean; isHidden:boolean; size:number|null; modified:number|null };
  type Directory = { path:string; parent:string|null; entries:Entry[] };
  type SortKey = "name"|"type"|"size"|"modified";
  type Tab = { id:number; path:string; title:string };
  type Density = "comfortable"|"compact"|"dense";
  type OperationKind = "copy"|"move"|"rename"|"mkdir"|"delete";
  type QueuedOperation = {id:number;kind:OperationKind;source:string;destination?:string;name?:string;status:"waiting"|"running"|"done"|"error";message?:string;progress?:number;transferred?:number;total?:number;speed?:number;currentFile?:string;elapsedMs?:number;paused?:boolean;phase?:string;conflictAction?:"replace"|"rename"|"skip";destinationName?:string};
  type HistoryEntry = {id:number;kind:OperationKind;label:string;source:string;destination?:string;timestamp:number;undoable:boolean;undone?:boolean};
  type RecycleEntry = {id:string;name:string;originalPath:string;deletedAt:number};
  type SearchResult = {name:string;path:string;isDir:boolean;size:number;modified:number;extension:string};
  type IndexProgress = {scanned:number;roots:number;currentPath:string;errors:number;phase:string};
  type PreviewResult = {kind:string;mime:string;content:string;size:number;truncated:boolean;message:string};
  type ExtensionAction = "copy-path"|"open-parent"|"search-current"|"toggle-hidden"|"toggle-inspector"|"toggle-split"|"refresh";
  type ExtensionCommand = {id:string;name:string;action:ExtensionAction;steps?:ExtensionAction[];shortcut?:string;condition?:"any"|"file"|"folder";extensionFilter?:string};
  type ExtensionPack = {id:string;name:string;description:string;enabled:boolean;commands:ExtensionCommand[];builtIn?:boolean};
  type ProfileSnapshot = {treeOpen:boolean;detailsOpen:boolean;splitOpen:boolean;showHidden:boolean;view:"list"|"grid";density:Density;accent:string;treeWidth:number;detailsWidth:number;secondaryWidth:number;maxConcurrentTransfers:number;sortBy:SortKey;ascending:boolean;favorites:string[];extensionPacks:ExtensionPack[];path?:string;secondaryPath?:string};
  type WorkspaceProfile = {id:string;name:string;description:string;builtIn:boolean;shortcut?:string;snapshot:ProfileSnapshot};
  type TransferProgress = {id:string;phase:string;currentFile:string;transferred:number;total:number;bytesPerSecond:number;percent:number;elapsedMs:number};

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
  let customPresets = $state<{id:string;name:string;tree:boolean;details:boolean;split:boolean;hidden:boolean;view:"list"|"grid";density:Density;accent:string;treeWidth:number;detailsWidth:number;secondaryWidth:number}[]>([]);
  let shortcutsOpen = $state(false);
  let treeOpen = $state(true);
  let splitOpen = $state(false);
  let secondaryPath = $state("");
  let secondaryEntries = $state<Entry[]>([]);
  let secondarySelected = $state("");
  let secondaryBusy = $state(false);
  let secondaryAddress = $state("");
  let secondaryWidth = $state(380);
  let secondaryResizing = $state(false);
  let secondaryResizeOriginX = 0;
  let secondaryResizeOriginWidth = 380;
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
  let operationQueue = $state<QueuedOperation[]>([]);
  let queueOpen = $state(false);
  let processingQueue = $state(false);
  let clipboardItems = $state<string[]>([]);
  let clipboardMode = $state<"copy"|"move">("copy");
  let nextOperationId = 1;
  let transferUnlisten:(()=>void)|undefined;
  let operationHistory = $state<HistoryEntry[]>([]);
  let historyOpen = $state(false);
  let historyLoaded = false;
  let recycleOpen = $state(false);
  let recycleEntries = $state<RecycleEntry[]>([]);
  let maxConcurrentTransfers = $state(2);
  let globalSearchOpen = $state(false);
  let selectedIndexRoots = $state<string[]>([]);
  let includeHiddenInIndex = $state(false);
  let indexProgress = $state<IndexProgress>({scanned:0,roots:0,currentPath:"",errors:0,phase:"idle"});
  let indexCount = $state(0);
  let indexing = $state(false);
  let searchQuery = $state("");
  let searchExtension = $state("");
  let searchKind = $state("all");
  let searchMinSize = $state("");
  let searchMaxSize = $state("");
  let searchResults = $state<SearchResult[]>([]);
  let searchPerformed = $state(false);
  let indexUnlisten:(()=>void)|undefined;
  let previewData = $state<PreviewResult|null>(null);
  let previewLoading = $state(false);
  let previewError = $state("");
  let previewRequest = 0;
  let moreActionsOpen = $state(false);
  let profilesOpen = $state(false);
  let activeProfileId = $state("custom-session");
  let profileNameDraft = $state("");
  let profileDescriptionDraft = $state("");
  let profileImportError = $state("");
  const builtInProfiles:WorkspaceProfile[] = [
    {id:"development",name:"Développement",description:"Arborescence et inspecteur, fichiers cachés, navigation dense.",builtIn:true,shortcut:"Ctrl+Alt+1",snapshot:{treeOpen:true,detailsOpen:true,splitOpen:true,showHidden:true,view:"list",density:"compact",accent:"blue",treeWidth:260,detailsWidth:300,secondaryWidth:420,maxConcurrentTransfers:2,sortBy:"name",ascending:true,favorites:[],extensionPacks:[]}},
    {id:"gaming",name:"Gaming",description:"Espace épuré, vue confortable et transferts limités.",builtIn:true,shortcut:"Ctrl+Alt+2",snapshot:{treeOpen:false,detailsOpen:false,splitOpen:false,showHidden:false,view:"grid",density:"comfortable",accent:"green",treeWidth:220,detailsWidth:252,secondaryWidth:380,maxConcurrentTransfers:1,sortBy:"name",ascending:true,favorites:[],extensionPacks:[]}},
    {id:"content",name:"Création de contenu",description:"Double panneau, inspecteur visible et aperçu confortable.",builtIn:true,shortcut:"Ctrl+Alt+3",snapshot:{treeOpen:true,detailsOpen:true,splitOpen:true,showHidden:false,view:"grid",density:"comfortable",accent:"violet",treeWidth:238,detailsWidth:320,secondaryWidth:480,maxConcurrentTransfers:2,sortBy:"modified",ascending:false,favorites:[],extensionPacks:[]}},
    {id:"system",name:"Administration système",description:"Arborescence dense, fichiers cachés et liste détaillée.",builtIn:true,shortcut:"Ctrl+Alt+4",snapshot:{treeOpen:true,detailsOpen:true,splitOpen:false,showHidden:true,view:"list",density:"dense",accent:"amber",treeWidth:280,detailsWidth:320,secondaryWidth:380,maxConcurrentTransfers:1,sortBy:"type",ascending:true,favorites:[],extensionPacks:[]}}
  ];
  let workspaceProfiles = $state<WorkspaceProfile[]>(builtInProfiles);
  let extensionsOpen = $state(false);
  let extensionName = $state("");
  let extensionAction = $state<ExtensionAction>("copy-path");
  let extensionCommandName = $state("");
  let extensionSteps = $state<ExtensionAction[]>([]);
  let extensionShortcut = $state("");
  let extensionCondition = $state<"any"|"file"|"folder">("any");
  let extensionFilter = $state("");
  let contextMenu = $state<{x:number;y:number;path:string}|null>(null);
  let extensionPacks = $state<ExtensionPack[]>([
    {id:"core-tools",name:"Outils essentiels",description:"Raccourcis pratiques pour les opérations courantes.",enabled:true,builtIn:true,commands:[{id:"core-copy-path",name:"Copier le chemin",action:"copy-path"},{id:"core-open-parent",name:"Ouvrir le dossier parent",action:"open-parent"}]},
    {id:"developer-tools",name:"Boîte à outils développeur",description:"Accès rapide aux chemins et à la recherche depuis le dossier courant.",enabled:true,builtIn:true,commands:[{id:"dev-search",name:"Rechercher dans ce dossier",action:"search-current"}]},
    {id:"workspace-tools",name:"Commandes d’espace de travail",description:"Contrôler les panneaux et actualiser la vue.",enabled:true,builtIn:true,commands:[{id:"ws-hidden",name:"Afficher / masquer les fichiers cachés",action:"toggle-hidden"},{id:"ws-inspector",name:"Afficher / masquer l’inspecteur",action:"toggle-inspector"},{id:"ws-split",name:"Basculer le double panneau",action:"toggle-split"},{id:"ws-refresh",name:"Actualiser le dossier",action:"refresh"}]}
  ]);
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
  async function loadPreview(path:string){
    const request=++previewRequest;previewLoading=true;previewError="";previewData=null;
    try{const result=await invoke<PreviewResult>("preview_file",{path});if(request===previewRequest)previewData=result;}
    catch(e){if(request===previewRequest)previewError=String(e);}
    finally{if(request===previewRequest)previewLoading=false;}
  }
  $effect(()=>{
    const entry=selectedEntry;
    if(!entry||entry.isDir){previewRequest++;previewData=null;previewLoading=false;previewError="";return;}
    void loadPreview(entry.path);
  });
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
  function selectedFilePaths(){
    const paths=entries.filter(e=>selectedPaths.has(e.path)).map(e=>e.path);
    return paths.length?paths:(selectedEntry?[selectedEntry.path]:[]);
  }
  function enqueueOperation(operation:Omit<QueuedOperation,"id"|"status">){
    operationQueue=[...operationQueue,{...operation,id:nextOperationId++,status:"waiting"}];
    queueOpen=true;void processOperationQueue();
  }
  async function runQueuedOperation(next:QueuedOperation){
    operationQueue=operationQueue.map(op=>op.id===next.id?{...op,status:"running" as const}:op);
    try{
      let destination=next.destination;
      if(next.kind==="mkdir")destination=await invoke<string>("create_directory",{parent:next.destination,name:next.name});
      else if(next.kind==="rename")destination=await invoke<string>("rename_path",{path:next.source,newName:next.name});
      else if(next.kind==="copy"||next.kind==="move")destination=await invoke<string>("transfer_path",{request:{id:String(next.id),source:next.source,destinationDir:next.destination,mode:next.kind,conflictAction:next.conflictAction??"skip",destinationName:next.destinationName??null}});
      else await invoke("delete_path",{path:next.source});
      const history:HistoryEntry={id:Date.now()+next.id,kind:next.kind,label:next.name??next.source.split(/[\\\\/]/).pop()??next.kind,source:next.source,destination,timestamp:Date.now(),undoable:next.kind==="rename"||next.kind==="delete"};
      operationHistory=[history,...operationHistory].slice(0,250);
      operationQueue=operationQueue.map(op=>op.id===next.id?{...op,status:"done" as const,message:"Terminé"}:op);
    }catch(e){operationQueue=operationQueue.map(op=>op.id===next.id?{...op,status:"error" as const,message:String(e)}:op);}
  }
  async function processOperationQueue(){
    if(processingQueue)return;processingQueue=true;
    try{
      const workers=Array.from({length:Math.max(1,Math.min(4,maxConcurrentTransfers))},async()=>{
        while(true){
          const next=operationQueue.find(op=>op.status==="waiting");if(!next)break;
          await runQueuedOperation(next);
        }
      });
      await Promise.all(workers);
    }finally{
      processingQueue=false;
      const moves=operationQueue.filter(op=>op.kind==="move");
      if(moves.length&&moves.every(op=>op.status==="done"))clipboardItems=[];
      await refresh();if(splitOpen&&secondaryPath)await navigateSecondary(secondaryPath);
    }
  }
  async function undoHistory(item:HistoryEntry){
    if(!item.undoable||item.undone)return;
    try{
      if(item.kind==="copy"||item.kind==="mkdir"){
        if(!item.destination)throw new Error("Destination inconnue.");
        await invoke("delete_path",{path:item.destination});
      }else if(item.kind==="move"){
        if(!item.destination)throw new Error("Destination inconnue.");
        const parent=item.source.slice(0,Math.max(item.source.lastIndexOf("\\"),item.source.lastIndexOf("/"))+1);
        await invoke("transfer_path",{request:{id:"undo-"+item.id,source:item.destination,destinationDir:parent,mode:"move",conflictAction:"skip",destinationName:null}});
      }else if(item.kind==="rename"){
        if(!item.destination)throw new Error("Destination inconnue.");
        const oldName=item.source.split(/[\\\\/]/).pop()??"";
        await invoke("rename_path",{path:item.destination,newName:oldName});
      }else if(item.kind==="delete")await invoke("restore_recycle_item",{originalPath:item.source});
      operationHistory=operationHistory.map(h=>h.id===item.id?{...h,undone:true}:h);
      await refresh();if(splitOpen&&secondaryPath)await navigateSecondary(secondaryPath);
    }catch(e){error="Annulation impossible : "+String(e);}
  }
  async function openRecycleBin(){try{recycleEntries=await invoke<RecycleEntry[]>("list_recycle_bin");recycleOpen=true;}catch(e){error=String(e);}}
  async function restoreRecycleEntry(item:RecycleEntry){try{await invoke("restore_recycle_item",{originalPath:item.originalPath});recycleEntries=recycleEntries.filter(x=>x.id!==item.id);await refresh();}catch(e){error=String(e);}}
  async function enqueueTransfer(source:string,destination:string,mode:"copy"|"move"){
    const name=source.split(/[\\\\/]/).pop()??source;
    const target=destination.replace(/[\\\\/]+$/,"")+(destination.includes("\\")?"\\":"/")+name;
    let conflictAction:"replace"|"rename"|"skip"="skip";let destinationName:string|undefined;
    const samePath=source.replace(/[\\\\/]+$/,"").toLowerCase()===target.replace(/[\\\\/]+$/,"").toLowerCase();
    if(samePath&&mode==="move")return;
    if(samePath||await invoke<boolean>("path_exists",{path:target})){
      const choice=prompt("Un élément nommé « "+name+" » existe déjà.\nR = remplacer (l'ancien ira dans la corbeille)\nN = conserver les deux avec un nouveau nom\nI = ignorer","N")?.trim().toLowerCase();
      if(choice==="r"&&!samePath)conflictAction="replace";
      else if(choice==="n"||samePath){conflictAction="rename";destinationName=prompt("Nom du nouvel élément :",name)?.trim()||undefined;if(!destinationName)return;}
      else return;
    }
    enqueueOperation({kind:mode,source,destination,conflictAction,destinationName});
  }
  async function dropInto(event:DragEvent,destination:string){
    event.preventDefault();const source=event.dataTransfer?.getData("text/plain");if(!source||source===destination)return;
    const sourceParent=source.slice(0,Math.max(source.lastIndexOf("\\"),source.lastIndexOf("/"))+1).replace(/[\\\\/]+$/,"").toLowerCase();
    const targetParent=destination.replace(/[\\\\/]+$/,"").toLowerCase();
    if(sourceParent===targetParent)return;
    const mode=confirm("Déplacer l’élément ici ?\nChoisir Annuler pour le copier.")?"move":"copy";await enqueueTransfer(source,destination,mode);
  }
  function createFolder(){const name=prompt("Nom du nouveau dossier :")?.trim();if(name)enqueueOperation({kind:"mkdir",source:currentPath,destination:currentPath,name});}
  function renameSelected(){
    const paths=selectedFilePaths();if(paths.length!==1){error="Sélectionne un seul élément pour le renommer.";return;}
    const current=paths[0].split(/[\\\\/]/).pop()||"";
    const name=prompt("Nouveau nom :",current)?.trim();if(name&&name!==current)enqueueOperation({kind:"rename",source:paths[0],name});
  }
  function copyFiles(cut=false){const paths=selectedFilePaths();if(!paths.length){error="Sélectionne au moins un élément.";return;}clipboardItems=paths;clipboardMode=cut?"move":"copy";queueOpen=true;}
  async function pasteFiles(){
    if(!clipboardItems.length){error="Le presse-papiers de fichiers est vide.";return;}
    const items=[...clipboardItems];for(const source of items)await enqueueTransfer(source,currentPath,clipboardMode);

  }
  function deleteSelected(){
    const paths=selectedFilePaths();if(!paths.length)return;
    const label=paths.length===1?paths[0].split(/[\\\\/]/).pop():paths.length+" éléments";
    if(!confirm("Mettre à la corbeille : "+label+" ?"))return;
    for(const source of paths)enqueueOperation({kind:"delete",source});
  }
  async function controlTransfer(id:number,action:"pause"|"resume"|"cancel"){
    try{await invoke("control_transfer",{id:String(id),action});operationQueue=operationQueue.map(op=>op.id===id?{...op,paused:action==="pause"?true:action==="resume"?false:op.paused}:op);}
    catch(e){error=String(e);}
  }
  function formatRate(value:number){return value<1024?value+" o/s":value<1048576?(value/1024).toFixed(1)+" Ko/s":(value/1048576).toFixed(1)+" Mo/s";}
  function formatDuration(ms:number){const sec=Math.max(0,Math.ceil(ms/1000));return sec<60?sec+" s":Math.floor(sec/60)+" min "+(sec%60)+" s";}
  function clearFinishedOperations(){operationQueue=operationQueue.filter(op=>op.status==="waiting"||op.status==="running");}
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
  function captureProfileSnapshot():ProfileSnapshot{
    return {treeOpen,detailsOpen,splitOpen,showHidden,view,density,accent,treeWidth,detailsWidth,secondaryWidth,maxConcurrentTransfers,sortBy,ascending,favorites:[...favorites],extensionPacks:extensionPacks.filter(p=>!p.builtIn).map(p=>({...p,commands:p.commands.map(c=>({...c,steps:c.steps?[...c.steps]:undefined}))})),path:currentPath,secondaryPath};
  }
  async function applyWorkspaceProfile(profile:WorkspaceProfile){
    const p=profile.snapshot;
    activeProfileId=profile.id;
    treeOpen=p.treeOpen;detailsOpen=p.detailsOpen;splitOpen=p.splitOpen;showHidden=p.showHidden;view=p.view;density=p.density;accent=p.accent;
    treeWidth=Math.max(180,Math.min(420,p.treeWidth));detailsWidth=Math.max(190,Math.min(420,p.detailsWidth));secondaryWidth=Math.max(260,Math.min(720,p.secondaryWidth));
    maxConcurrentTransfers=Math.max(1,Math.min(4,p.maxConcurrentTransfers));sortBy=p.sortBy;ascending=p.ascending;
    favorites=[...p.favorites];
    const profileCommands=profile.builtIn?extensionPacks.filter(x=>!x.builtIn):p.extensionPacks.map(x=>({...x,builtIn:false}));
    extensionPacks=[...builtInExtensions(),...profileCommands];
    profilesOpen=false;settingsOpen=false;
    if(p.path)await navigate(p.path);
    else await refresh();
    if(splitOpen&&p.secondaryPath)await navigateSecondary(p.secondaryPath);
    else if(splitOpen)await navigateSecondary(secondaryPath||currentPath);
  }
  function builtInExtensions():ExtensionPack[]{
    return [
      {id:"core-tools",name:"Outils essentiels",description:"Raccourcis pratiques pour les opérations courantes.",enabled:true,builtIn:true,commands:[{id:"core-copy-path",name:"Copier le chemin",action:"copy-path"},{id:"core-open-parent",name:"Ouvrir le dossier parent",action:"open-parent"}]},
      {id:"developer-tools",name:"Boîte à outils développeur",description:"Accès rapide à la recherche.",enabled:true,builtIn:true,commands:[{id:"dev-search",name:"Rechercher dans ce dossier",action:"search-current"}]},
      {id:"workspace-tools",name:"Commandes d’espace de travail",description:"Contrôler les panneaux et actualiser la vue.",enabled:true,builtIn:true,commands:[{id:"ws-hidden",name:"Afficher / masquer les fichiers cachés",action:"toggle-hidden"},{id:"ws-inspector",name:"Afficher / masquer l’inspecteur",action:"toggle-inspector"},{id:"ws-split",name:"Basculer le double panneau",action:"toggle-split"},{id:"ws-refresh",name:"Actualiser le dossier",action:"refresh"}]}
    ];
  }
  function createWorkspaceProfile(){
    const name=profileNameDraft.trim();
    if(!name){error="Donne un nom au profil.";return;}
    if(workspaceProfiles.length>=44){error="Limite de 40 profils personnalisés atteinte.";return;}
    if(workspaceProfiles.some(p=>p.name.trim().toLowerCase()===name.toLowerCase())){error="Un profil porte déjà ce nom.";return;}
    const profile:WorkspaceProfile={id:"profile-"+Date.now()+"-"+Math.random().toString(36).slice(2),name:name.slice(0,48),description:profileDescriptionDraft.trim().slice(0,140)||"Profil personnalisé.",builtIn:false,snapshot:captureProfileSnapshot()};
    workspaceProfiles=[...workspaceProfiles,profile];activeProfileId=profile.id;profileNameDraft="";profileDescriptionDraft="";error="";
  }
  function updateActiveProfile(){
    const profile=workspaceProfiles.find(p=>p.id===activeProfileId);
    if(!profile||profile.builtIn){error="Crée une copie personnalisée pour modifier ce profil.";return;}
    workspaceProfiles=workspaceProfiles.map(p=>p.id===profile.id?{...p,snapshot:captureProfileSnapshot()}:p);error="Profil mis à jour.";
  }
  function duplicateWorkspaceProfile(profile:WorkspaceProfile){
    if(workspaceProfiles.length>=45){error="Limite de 40 profils personnalisés atteinte.";return;}
    const base=(profile.name+" (copie)").slice(0,48);let name=base,n=2;
    while(workspaceProfiles.some(p=>p.name.toLowerCase()===name.toLowerCase()))name=(base.slice(0,Math.max(1,45-String(n).length))+" "+n++);
    const copy:WorkspaceProfile={...profile,id:"profile-"+Date.now()+"-"+Math.random().toString(36).slice(2),name,builtIn:false,shortcut:undefined,snapshot:{...profile.snapshot,favorites:[...profile.snapshot.favorites],extensionPacks:profile.snapshot.extensionPacks.map(p=>({...p,commands:p.commands.map(c=>({...c,steps:c.steps?[...c.steps]:undefined}))}))}};
    workspaceProfiles=[...workspaceProfiles,copy];activeProfileId=copy.id;error="";
  }
  function deleteWorkspaceProfile(id:string){
    const profile=workspaceProfiles.find(p=>p.id===id);if(!profile||profile.builtIn)return;
    if(!window.confirm("Supprimer le profil « "+profile.name+" » ? Cette action ne peut pas être annulée."))return;
    workspaceProfiles=workspaceProfiles.filter(p=>p.id!==id);
    if(activeProfileId===id){const fallback=workspaceProfiles.find(p=>p.id==="development")??builtInProfiles[0];void applyWorkspaceProfile(fallback);}
  }
  function exportWorkspaceProfiles(){
    const payload={format:"mrs-explorer-profiles",version:1,profiles:workspaceProfiles.filter(p=>!p.builtIn)};
    const url=URL.createObjectURL(new Blob([JSON.stringify(payload,null,2)],{type:"application/json"}));
    const a=document.createElement("a");a.href=url;a.download="mrs-explorer-profiles.json";document.body.appendChild(a);a.click();a.remove();window.setTimeout(()=>URL.revokeObjectURL(url),1000);
  }
  async function importWorkspaceProfiles(event:Event){
    const input=event.currentTarget as HTMLInputElement;const file=input.files?.[0];if(!file)return;
    try{
      if(file.size>1024*1024)throw new Error("Fichier trop volumineux (limite 1 Mo).");
      const data=JSON.parse(await file.text());
      if(!data||data.format!=="mrs-explorer-profiles"||data.version!==1||!Array.isArray(data.profiles)||data.profiles.length>40)throw new Error("Format de profils invalide.");
      if(workspaceProfiles.length+data.profiles.length>44)throw new Error("Il ne reste pas assez de place pour importer ces profils.");
      const imported:WorkspaceProfile[]=data.profiles.map((raw:any)=>{
        if(!raw||typeof raw!=="object")throw new Error("Entrée de profil invalide.");
        const p=raw.snapshot;
        if(!raw.name||typeof raw.name!=="string"||!p||typeof p!=="object"||!["list","grid"].includes(p.view)||!["comfortable","compact","dense"].includes(p.density)||!["blue","violet","green","amber"].includes(p.accent)||!Array.isArray(p.favorites)||!Array.isArray(p.extensionPacks))throw new Error("Un profil contient des paramètres invalides.");
        const validPacks:ExtensionPack[]=p.extensionPacks.map((pack:any)=>{
          if(!pack.name||!Array.isArray(pack.commands)||pack.commands.length>100)throw new Error("Groupe d’extensions invalide.");
          const commands=pack.commands.map((c:any)=>{
            const steps=Array.isArray(c.steps)?c.steps:[c.action];const allowed:ExtensionAction[]=["copy-path","open-parent","search-current","toggle-hidden","toggle-inspector","toggle-split","refresh"];
            if(!c.name||!steps.length||steps.length>12||steps.some((a:unknown)=>!allowed.includes(a as ExtensionAction)))throw new Error("Commande de profil invalide.");
            return {id:"profile-cmd-"+Date.now()+"-"+Math.random().toString(36).slice(2),name:String(c.name).slice(0,80),action:steps[0],steps,shortcut:typeof c.shortcut==="string"?c.shortcut.slice(0,24):"",condition:["any","file","folder"].includes(c.condition)?c.condition:"any",extensionFilter:typeof c.extensionFilter==="string"?c.extensionFilter.slice(0,16):""};
          });
          return {id:"profile-pack-"+Date.now()+"-"+Math.random().toString(36).slice(2),name:String(pack.name).slice(0,48),description:String(pack.description||"").slice(0,140),enabled:!!pack.enabled,builtIn:false,commands};
        });
        return {id:"profile-import-"+Date.now()+"-"+Math.random().toString(36).slice(2),name:String(raw.name).slice(0,48),description:String(raw.description||"Profil importé").slice(0,140),builtIn:false,snapshot:{treeOpen:!!p.treeOpen,detailsOpen:!!p.detailsOpen,splitOpen:!!p.splitOpen,showHidden:!!p.showHidden,view:p.view,density:p.density,accent:p.accent,treeWidth:Math.max(180,Math.min(420,Number(p.treeWidth)||238)),detailsWidth:Math.max(190,Math.min(420,Number(p.detailsWidth)||252)),secondaryWidth:Math.max(260,Math.min(720,Number(p.secondaryWidth)||380)),maxConcurrentTransfers:Math.max(1,Math.min(4,Number(p.maxConcurrentTransfers)||2)),sortBy:["name","type","size","modified"].includes(p.sortBy)?p.sortBy:"name",ascending:p.ascending!==false,favorites:p.favorites.filter((x:unknown)=>typeof x==="string").slice(0,100),extensionPacks:validPacks,path:typeof p.path==="string"?p.path.slice(0,1024):"",secondaryPath:typeof p.secondaryPath==="string"?p.secondaryPath.slice(0,1024):""}};
      });
      const names=new Set(workspaceProfiles.map(p=>p.name.toLowerCase()));
      const unique=imported.map(p=>{let name=p.name,n=2;while(names.has(name.toLowerCase()))name=(p.name+" ("+(n++)+")").slice(0,48);names.add(name.toLowerCase());return {...p,name};});
      workspaceProfiles=[...workspaceProfiles,...unique];profileImportError="";
    }catch(e){profileImportError=String(e);}
    finally{input.value="";}
  }
  function resetWorkspaceProfiles(){workspaceProfiles=builtInProfiles;activeProfileId="development";}
  function applyPreset(id:string){
    const p=presets.find(x=>x.id===id)??customPresets.find(x=>x.id===id);if(!p)return;
    treeOpen=p.tree;detailsOpen=p.details;view=p.view;density=p.density;
    if("accent" in p)accent=p.accent;
    if("treeWidth" in p)treeWidth=p.treeWidth;
    if("detailsWidth" in p)detailsWidth=p.detailsWidth;
    if("secondaryWidth" in p)secondaryWidth=p.secondaryWidth;
    if("split" in p){splitOpen=p.split;if(p.split)void navigateSecondary(secondaryPath||currentPath);}
    if("hidden" in p)showHidden=p.hidden;
    settingsOpen=false;refresh();
  }
  async function runExtensionAction(action:ExtensionAction){
    const entry=selectedEntry;
    if(action==="copy-path"){
      const path=entry?.path||currentPath;
      try{await navigator.clipboard.writeText(path);}catch(e){error="Copie impossible : "+String(e);}
    }else if(action==="open-parent"){
      const path=entry?.path||currentPath;
      const separator=Math.max(path.lastIndexOf("\\"),path.lastIndexOf("/"));
      const parent=separator<0?"":separator===2&&path[1]===":"?path.slice(0,3):separator===0?path.slice(0,1):path.slice(0,separator);
      if(parent)await navigate(parent);
    }else if(action==="search-current"){
      searchQuery="";searchExtension="";searchKind="all";searchResults=[];searchPerformed=false;globalSearchOpen=true;
    }else if(action==="toggle-hidden"){
      showHidden=!showHidden;await refresh();
    }else if(action==="toggle-inspector")detailsOpen=!detailsOpen;
    else if(action==="toggle-split")await toggleSplitPane();
    else if(action==="refresh")await refresh();
  }
  async function runExtensionCommand(command:ExtensionCommand){
    const entry=selectedEntry;
    if(!canRunExtensionCommand(command,entry))return;
    const steps=command.steps?.length?command.steps:[command.action];
    for(const action of steps)await runExtensionAction(action);
    contextMenu=null;extensionsOpen=false;
  }
  function toggleExtension(id:string){
    extensionPacks=extensionPacks.map(pack=>pack.id===id?{...pack,enabled:!pack.enabled}:pack);
  }
  function addExtensionStep(){extensionSteps=[...extensionSteps,extensionAction];}
  function removeExtensionStep(index:number){extensionSteps=extensionSteps.filter((_,i)=>i!==index);}
  function addExtensionCommand(){
    const name=extensionCommandName.trim();
    if(!name){error="Donne un nom à la commande.";return;}
    const packName=extensionName.trim()||"Mes commandes";
    const steps=extensionSteps.length?[...extensionSteps,extensionAction]:[extensionAction];
    const command:ExtensionCommand={id:"cmd-"+Date.now(),name,action:steps[0],steps,shortcut:extensionShortcut.trim(),condition:extensionCondition,extensionFilter:extensionFilter.trim()};
    let pack=extensionPacks.find(p=>p.id==="user-commands");
    if(!pack){pack={id:"user-commands",name:packName,description:"Commandes personnalisées créées dans MRS Explorer.",enabled:true,commands:[]};extensionPacks=[...extensionPacks,pack];}
    extensionPacks=extensionPacks.map(p=>p.id==="user-commands"?{...p,name:packName,commands:[...p.commands,command]}:p);
    extensionCommandName="";extensionSteps=[];extensionShortcut="";extensionCondition="any";extensionFilter="";
  }
  function removeExtensionCommand(id:string){
    extensionPacks=extensionPacks.map(p=>({...p,commands:p.commands.filter(c=>c.id!==id)})).filter(p=>p.builtIn||p.commands.length>0);
  }
  function exportExtensions(){
    const data=JSON.stringify({format:"mrs-explorer-extensions",version:1,extensions:extensionPacks.filter(p=>!p.builtIn)},null,2);
    const url=URL.createObjectURL(new Blob([data],{type:"application/json"}));
    const a=document.createElement("a");a.href=url;a.download="mrs-explorer-extensions.json";a.click();URL.revokeObjectURL(url);
  }
  async function importExtensions(event:Event){
    const input=event.currentTarget as HTMLInputElement;const file=input.files?.[0];if(!file)return;
    try{
      if(file.size>512*1024)throw new Error("Fichier trop volumineux (limite 512 Ko).");
      const data=JSON.parse(await file.text());
      if(data.format!=="mrs-explorer-extensions"||!Array.isArray(data.extensions))throw new Error("Format de fichier non reconnu.");
      const allowed:ExtensionAction[]=["copy-path","open-parent","search-current","toggle-hidden","toggle-inspector","toggle-split","refresh"];
      const imported:ExtensionPack[]=data.extensions.map((p:any)=>({...p,builtIn:false,enabled:!!p.enabled,commands:Array.isArray(p.commands)?p.commands.map((c:any)=>{const rawSteps=Array.isArray(c.steps)?c.steps:[c.action];const steps=rawSteps.filter((a:unknown)=>allowed.includes(a as ExtensionAction));if(!c.name||!steps.length||steps.length>12||steps.length!==rawSteps.length)throw new Error("Commande invalide dans le fichier.");return {id:"import-"+Date.now()+"-"+Math.random().toString(36).slice(2),name:String(c.name).slice(0,80),action:steps[0],steps,shortcut:typeof c.shortcut==="string"?c.shortcut.slice(0,24):"",condition:["any","file","folder"].includes(c.condition)?c.condition:"any",extensionFilter:typeof c.extensionFilter==="string"?c.extensionFilter.slice(0,16):""};}):[]}));
      if(imported.some(p=>!p.name||p.name.length>80||p.commands.length>100))throw new Error("Groupe invalide ou trop volumineux.");
      extensionPacks=[...extensionPacks.filter(p=>p.builtIn),...extensionPacks.filter(p=>!p.builtIn),...imported];
    }catch(e){error="Import des extensions : "+String(e);}
    finally{input.value="";}
  }
  function canRunExtensionCommand(command:ExtensionCommand,entry:Entry|null){
    if(command.condition==="file"&&(!entry||entry.isDir))return false;
    if(command.condition==="folder"&&(!entry||!entry.isDir))return false;
    if(command.extensionFilter?.trim()&&(!entry||entry.isDir||entry.name.split(".").pop()?.toLowerCase()!==command.extensionFilter.trim().replace(/^\\./,"").toLowerCase()))return false;
    return true;
  }
  function openExtensionContextMenu(event:MouseEvent,entry:Entry){
    event.preventDefault();selectEntry(entry,event);
    contextMenu={x:Math.min(event.clientX,window.innerWidth-260),y:Math.min(event.clientY,window.innerHeight-220),path:entry.path};
  }
  function savePreset(){
    const name=prompt("Nom de cette disposition :")?.trim();if(!name)return;
    const preset={id:"custom-"+Date.now(),name,tree:treeOpen,details:detailsOpen,split:splitOpen,hidden:showHidden,view,density,accent,treeWidth,detailsWidth,secondaryWidth};
    customPresets=[...customPresets,preset];
  }
  function startDetailsResize(e:PointerEvent){e.preventDefault();detailsResizing=true;detailsResizeOriginX=e.clientX;detailsResizeOriginWidth=detailsWidth;}
  function resizeDetails(e:PointerEvent){if(!detailsResizing)return;detailsWidth=Math.max(190,Math.min(420,detailsResizeOriginWidth+detailsResizeOriginX-e.clientX));}
  function stopDetailsResize(){detailsResizing=false;}
  function startSecondaryResize(e:PointerEvent){e.preventDefault();secondaryResizing=true;secondaryResizeOriginX=e.clientX;secondaryResizeOriginWidth=secondaryWidth;}
  function resizeSecondary(e:PointerEvent){if(!secondaryResizing)return;secondaryWidth=Math.max(260,Math.min(720,secondaryResizeOriginWidth+secondaryResizeOriginX-e.clientX));}
  function stopSecondaryResize(){secondaryResizing=false;}
  function onAuxClick(e:MouseEvent){
    if(e.button===3){e.preventDefault();goBack();}
    else if(e.button===4){e.preventDefault();goForward();}
  }
  function matchesShortcut(e:KeyboardEvent,shortcut:string){
    const parts=shortcut.toLowerCase().split("+").map(x=>x.trim());
    const wantsCtrl=parts.includes("ctrl"),wantsAlt=parts.includes("alt"),wantsShift=parts.includes("shift");
    const keyPart=parts.find(x=>!["ctrl","alt","shift"].includes(x));
    return !!keyPart&&(e.ctrlKey||e.metaKey)===wantsCtrl&&e.altKey===wantsAlt&&e.shiftKey===wantsShift&&e.key.toLowerCase()===keyPart;
  }
  function focusSearch(){document.getElementById("search-input")?.focus();}
  function onKeydown(e:KeyboardEvent){
    const target=e.target;
    const typing=target instanceof HTMLInputElement||target instanceof HTMLTextAreaElement||target instanceof HTMLSelectElement;
    const mod=e.ctrlKey||e.metaKey;
    const key=e.key.toLowerCase();
    if(e.ctrlKey&&e.altKey&&["1","2","3","4"].includes(e.key)){const profile=workspaceProfiles.find(p=>p.builtIn&&p.shortcut==="Ctrl+Alt+"+e.key);if(profile){e.preventDefault();void applyWorkspaceProfile(profile);return;}}
    if(mod&&e.shiftKey&&key==="x"){e.preventDefault();extensionsOpen=!extensionsOpen;return;}
    if(!typing){const shortcut=extensionPacks.filter(p=>p.enabled).flatMap(p=>p.commands).find(c=>c.shortcut&&matchesShortcut(e,c.shortcut));if(shortcut){e.preventDefault();void runExtensionCommand(shortcut);return;}}
    if(mod&&key==="l"){e.preventDefault();addressEditing=true;addressDraft=currentPath;requestAnimationFrame(()=>document.getElementById("address-input")?.focus());return;}
    if(mod&&key==="r"||e.key==="F5"){e.preventDefault();refresh();return;}
    if(mod&&key==="t"){e.preventDefault();openTab();return;}
    if(mod&&e.shiftKey&&key==="p"){e.preventDefault();toggleSplitPane();return;}
    if(mod&&e.shiftKey&&key==="e"){e.preventDefault();void expandCurrentBranch();return;}
    if(mod&&e.shiftKey&&key==="f"){e.preventDefault();openGlobalSearch();return;}
    if(e.key==="F1"){e.preventDefault();shortcutsOpen=!shortcutsOpen;return;}
    if(e.altKey&&e.key==="Enter"){e.preventDefault();detailsOpen=true;return;}
    if(mod&&key==="w"){e.preventDefault();closeTab(activeTab);return;}
    if(mod&&key==="e"||mod&&key==="f"||e.key==="F3"){e.preventDefault();focusSearch();return;}
    if(mod&&e.key==="Tab"){e.preventDefault();const i=tabs.findIndex(t=>t.id===activeTab);const step=e.shiftKey?-1:1;switchTab(tabs[(i+step+tabs.length)%tabs.length]);return;}
    if(mod&&/^[1-9]$/.test(e.key)){const tab=tabs[Number(e.key)-1];if(tab){e.preventDefault();switchTab(tab);}return;}
    if(e.altKey&&e.key==="ArrowLeft"){e.preventDefault();goBack();return;}
    if(e.altKey&&e.key==="ArrowRight"){e.preventDefault();goForward();return;}
    if(e.altKey&&e.key==="ArrowUp"){e.preventDefault();goUp();return;}
    if(e.altKey&&key==="h"){e.preventDefault();showHidden=!showHidden;refresh();return;}
    if(e.key==="Backspace"&&!typing){e.preventDefault();goUp();return;}
    if(e.key==="Escape"){if(moreActionsOpen){moreActionsOpen=false;return;}filter="";settingsOpen=false;shortcutsOpen=false;addressEditing=false;selected="";selectedPaths=new Set();return;}
    if(e.key==="/"&&!typing){e.preventDefault();focusSearch();return;}
    if(typing)return;
    if(e.key==="ArrowDown"){e.preventDefault();moveSelection(1,e.shiftKey);return;}
    if(e.key==="ArrowUp"){e.preventDefault();moveSelection(-1,e.shiftKey);return;}
    if(mod&&key==="a"){e.preventDefault();selectAll();return;}
    if(mod&&key==="c"){e.preventDefault();copyFiles(false);return;}
    if(mod&&key==="x"){e.preventDefault();copyFiles(true);return;}
    if(mod&&key==="v"){e.preventDefault();pasteFiles();return;}
    if(mod&&e.shiftKey&&key==="n"){e.preventDefault();createFolder();return;}
    if(e.key==="F2"){e.preventDefault();renameSelected();return;}
    if(e.key==="Enter"&&selectedEntry?.isDir){e.preventDefault();navigate(selectedEntry.path);return;}
    if(e.key==="Home"&&visibleEntries.length){e.preventDefault();selectEntry(visibleEntries[0]);return;}
    if(e.key==="End"&&visibleEntries.length){e.preventDefault();selectEntry(visibleEntries.at(-1)!);return;}
    if(e.key==="Delete"&&selectedCount){e.preventDefault();deleteSelected();}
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
  function isFavorite(path:string=currentPath){return favorites.includes(path);}
  function openGlobalSearch(){
    selectedIndexRoots=drives.filter(d=>selectedIndexRoots.includes(d));
    if(!selectedIndexRoots.length)selectedIndexRoots=[...drives];
    globalSearchOpen=true;
  }
  async function startIndexing(){
    if(indexing)return;
    indexing=true;searchResults=[];searchPerformed=false;indexProgress={scanned:0,roots:selectedIndexRoots.length,currentPath:"",errors:0,phase:"starting"};
    try{indexCount=await invoke<number>("index_directories",{roots:selectedIndexRoots,includeHidden:includeHiddenInIndex});indexProgress={...indexProgress,scanned:indexCount,phase:"completed"};}
    catch(e){error="Indexation : "+String(e);indexProgress={...indexProgress,phase:"error"};}
    finally{indexing=false;}
  }
  async function runGlobalSearch(){
    if(!searchQuery.trim()&&!searchExtension.trim()){error="Saisis un nom, un mot ou une extension à rechercher.";return;}
    if(indexCount===0){error="Index vide : lance d’abord l’indexation des emplacements.";return;}
    try{
      const min=searchMinSize.trim()?Math.max(0,Number(searchMinSize)*1024*1024):null;
      const max=searchMaxSize.trim()?Math.max(0,Number(searchMaxSize)*1024*1024):null;
      searchResults=await invoke<SearchResult[]>("search_index",{query:searchQuery,extension:searchExtension,kind:searchKind,minSize:min,maxSize:max,limit:1000});searchPerformed=true;
    }catch(e){error="Recherche : "+String(e);}
  }
  async function openSearchResult(item:SearchResult){
    const path=item.isDir?item.path:item.path.slice(0,Math.max(item.path.lastIndexOf("\\"),item.path.lastIndexOf("/")));
    if(!path)return;
    await navigate(path);
    if(!item.isDir){selected=item.path;selectedPaths=new Set([item.path]);selectionAnchor=item.path;}
    globalSearchOpen=false;
  }
  async function init(){
    try{
      const savedHistory=localStorage.getItem("mrs-explorer-history");if(savedHistory)operationHistory=JSON.parse(savedHistory);historyLoaded=true;
      const saved=localStorage.getItem("mrs-explorer-settings");
      if(saved){
        const s=JSON.parse(saved);
        treeOpen=s.treeOpen??true;detailsOpen=s.detailsOpen??true;view=s.view??"list";
        density=s.density??(s.compact?"compact":"comfortable");accent=s.accent??"blue";
        showHidden=s.showHidden??false;favorites=s.favorites??[];extensionPacks=s.extensions??extensionPacks;treeWidth=Math.max(180,Math.min(420,s.treeWidth??238));detailsWidth=Math.max(190,Math.min(420,s.detailsWidth??252));secondaryWidth=Math.max(260,Math.min(720,s.secondaryWidth??380));customPresets=s.customPresets??[];maxConcurrentTransfers=Math.max(1,Math.min(4,s.maxConcurrentTransfers??2));workspaceProfiles=Array.isArray(s.workspaceProfiles)&&s.workspaceProfiles.length?[...builtInProfiles,...s.workspaceProfiles.filter((p:WorkspaceProfile)=>!p.builtIn)]:builtInProfiles;activeProfileId=workspaceProfiles.some(p=>p.id===s.activeProfileId)?s.activeProfileId:"custom-session";
      }
    }catch{}
    try{
      drives=await invoke<string[]>("get_drives");
      if(drives.length){tabs=[{id:1,path:drives[0],title:folderName(drives[0])}];await navigate(drives[0]);}
    }catch(e){error=String(e);}
  }
  $effect(()=>{
    localStorage.setItem("mrs-explorer-settings",JSON.stringify({treeOpen,treeWidth,detailsOpen,detailsWidth,secondaryWidth,view,density,accent,showHidden,favorites,customPresets,maxConcurrentTransfers,extensions:extensionPacks,workspaceProfiles,activeProfileId}));
    if(historyLoaded)localStorage.setItem("mrs-explorer-history",JSON.stringify(operationHistory));
  });
  onMount(()=>{
    let disposed=false;
    listen<TransferProgress>("mrs-transfer-progress",event=>{
      const p=event.payload;const id=Number(p.id);
      operationQueue=operationQueue.map(op=>op.id===id?{...op,progress:p.percent,transferred:p.transferred,total:p.total,speed:p.bytesPerSecond,currentFile:p.currentFile,elapsedMs:p.elapsedMs,phase:p.phase,paused:p.phase==="paused"}:op);
    }).then(unlisten=>{if(disposed)unlisten();else transferUnlisten=unlisten;});
    listen<IndexProgress>("mrs-index-progress",event=>{indexProgress=event.payload;}).then(unlisten=>{if(disposed)unlisten();else indexUnlisten=unlisten;});
    void init();
    return ()=>{disposed=true;transferUnlisten?.();indexUnlisten?.();};
  });
  function fileType(name:string){
    const ext=name.split(".").pop()?.toLowerCase()||"";
    const types:Record<string,string>={exe:"Application",msi:"Installateur",pdf:"Document PDF",txt:"Fichier texte",md:"Markdown",docx:"Document Word",xlsx:"Classeur Excel",pptx:"Présentation",png:"Image PNG",jpg:"Image JPEG",jpeg:"Image JPEG",webp:"Image WebP",gif:"Image GIF",bmp:"Image BMP",ico:"Icône",svg:"Image vectorielle",mp4:"Vidéo MP4",mkv:"Vidéo",mov:"Vidéo MOV",webm:"Vidéo WebM",mp3:"Audio MP3",wav:"Audio WAV",ogg:"Audio OGG",flac:"Audio FLAC",m4a:"Audio M4A",zip:"Archive ZIP",rar:"Archive RAR","7z":"Archive 7-Zip",rs:"Code Rust",py:"Script Python",js:"JavaScript",ts:"TypeScript",svelte:"Composant Svelte",vue:"Composant Vue",json:"Fichier JSON",toml:"Configuration"};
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
<svelte:window onkeydown={onKeydown} onauxclick={onAuxClick} onpointerdown={(e)=>{if(!(e.target instanceof Element)||!e.target.closest(".secondary-actions-wrap"))moreActionsOpen=false;}} onpointermove={(e)=>{resizeTree(e);resizeDetails(e);resizeSecondary(e);}} onpointerup={()=>{stopTreeResize();stopDetailsResize();stopSecondaryResize();}}/>

<div class="app-shell" data-accent={accent} data-density={density}>
  <header class="appbar">
    <div class="brand"><div class="brand-symbol">M</div><div class="brand-copy"><b>MRS <span>Explorer</span></b><small>WORKSPACE / LOCAL FILE SYSTEM</small></div></div>
    <div class="appbar-center"><span class="connection-dot"></span>SESSION LOCALE <span class="appbar-separator">/</span> {drives.length} LECTEUR(S) <span class="appbar-separator">/</span><button class="active-profile-chip" onclick={()=>profilesOpen=true} title="Changer de profil">{workspaceProfiles.find(p=>p.id===activeProfileId)?.name||"Session personnalisée"}</button></div>
    <div class="appbar-actions">
      <button class={["tool-button", { active: treeOpen }]}  title="Arborescence" onclick={()=>treeOpen=!treeOpen}>▥</button>
      <button class={["tool-button", { active: splitOpen }]}  title="Double panneau · Ctrl+Maj+P" onclick={toggleSplitPane}>◫</button>
      <button class={["tool-button", { active: detailsOpen }]}  title="Inspecteur" onclick={()=>detailsOpen=!detailsOpen}>▤</button>
      <button class={["tool-button", { active: settingsOpen }]}  title="Personnaliser" onclick={()=>settingsOpen=!settingsOpen}>⚙</button>
      <button class={["tool-button", { active: globalSearchOpen }]}  title="Recherche globale indexée" onclick={openGlobalSearch}>⌕</button>
      <button class={["tool-button", { active: shortcutsOpen }]}  title="Raccourcis clavier" onclick={()=>shortcutsOpen=!shortcutsOpen}>⌨</button>
      <button class={["tool-button", { active: extensionsOpen }]}  title="Extensions et commandes" onclick={()=>extensionsOpen=!extensionsOpen}>⌘</button>
      <button class={["tool-button", { active: profilesOpen }]}  title="Profils de travail" onclick={()=>profilesOpen=!profilesOpen}>▣</button>
    </div>
  </header>

  <div class="tabbar">
    <div class="tabs">
      {#each tabs as tab (tab.id)}
        <button  class={["tab", { active: activeTab===tab.id }]} onclick={()=>switchTab(tab)}>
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
      <button class={["address-favorite", { active: isFavorite() }]}  onclick={()=>toggleFavorite()} title={isFavorite()?"Retirer des favoris":"Ajouter aux favoris"} aria-label={isFavorite()?"Retirer des favoris":"Ajouter aux favoris"}>{isFavorite()?"★":"☆"}</button>
      <span class="address-hint">CTRL L</span>
    </div>
    <label class="searchbox"><span>⌕</span><input id="search-input" bind:value={filter} placeholder="Filtrer ce dossier…" aria-label="Filtrer les éléments du dossier"/>{#if filter}<button class="search-clear" type="button" aria-label="Effacer le filtre" onclick={()=>filter=""}>×</button>{/if}<kbd>/</kbd></label>
  </div>

  <div class="main-layout">
    {#if treeOpen}
      <aside class="tree-sidebar" style="width:{treeWidth}px">
        <div class="pane-heading"><span>EXPLORER</span><div class="tree-heading-actions"><button class="tree-mini-action" onclick={expandCurrentBranch} title="Déployer le chemin actuel">◎</button><button class="tree-mini-action" onclick={collapseTree} title="Réduire toutes les branches">⌄</button><button class="subtle-button" onclick={()=>treeOpen=false} title="Masquer l’arborescence">‹</button></div></div>
        <div class="quick-access">
          <div class="group-label">NAVIGATION</div>
          <button class={["place-row", { current: currentPath===drives[0] }]}  onclick={()=>drives[0]&&navigate(drives[0])}><span class="place-icon">⌂</span><span>Ce PC</span><kbd>PC</kbd></button>
          <div class="group-label section-gap">FAVORIS <button class="tiny-add" onclick={()=>toggleFavorite()} title="Ajouter l'emplacement actuel">＋</button></div>
          {#if favorites.length===0}<div class="tree-empty">Ajoute un dossier avec le bouton ☆ de la barre d'adresse.</div>{:else}
            {#each favorites as path}<button class="place-row favorite-row" onclick={()=>navigate(path)}><span class="place-icon">☆</span><span>{folderName(path)}</span></button>{/each}
          {/if}
          <div class="group-label section-gap">LECTEURS ET DOSSIERS</div>
          {#each drives as drive}
            <div class="tree-item">
              <div class={["tree-row", { current: currentPath.toLowerCase()===drive.toLowerCase() }]} >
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
      <div class={["tree-resize-handle", { dragging: treeResizing }]}  role="separator" aria-label="Redimensionner l’arborescence" aria-orientation="vertical" onpointerdown={startTreeResize} ondblclick={()=>treeWidth=238}><span></span></div>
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
              <button  onclick={()=>navigate(crumbs.slice(0,i+1).join(currentPath.includes("\\")?"\\":"/")+(currentPath.includes("\\")?"\\":"/"))} class={{ "crumb-current": i===crumbs.length-1 }}>{crumb}</button>
            {/each}
          </div>
        </div>
        <div class="heading-actions">
          <div class="primary-actions">
            <button class="action-button primary-action" onclick={createFolder} title="Nouveau dossier · Ctrl+Maj+N"><span class="action-icon">＋</span><span>Nouveau</span></button>
            <button class="action-button" disabled={!selectedCount} onclick={renameSelected} title="Renommer · F2">Renommer</button>
            <span class="action-divider"></span>
            <button class="action-button icon-action" disabled={!selectedCount} onclick={()=>copyFiles(false)} title="Copier · Ctrl+C" aria-label="Copier">▢</button>
            <button class="action-button icon-action" disabled={!selectedCount} onclick={()=>copyFiles(true)} title="Couper · Ctrl+X" aria-label="Couper">✂</button>
            <button class="action-button icon-action" disabled={!clipboardItems.length} onclick={pasteFiles} title="Coller · Ctrl+V" aria-label="Coller">▣</button>
            <button class="action-button danger-action" disabled={!selectedCount} onclick={deleteSelected} title="Mettre à la corbeille · Suppr">Supprimer</button>
          </div>
          <div class="secondary-actions-wrap">
            <button class={["action-button more-actions-trigger", { active: moreActionsOpen }]}  aria-expanded={moreActionsOpen} aria-haspopup="menu" onclick={()=>moreActionsOpen=!moreActionsOpen}>Plus <span aria-hidden="true">⌄</span></button>
            {#if moreActionsOpen}
              <div class="more-actions-menu" role="menu">
                <button role="menuitem" onclick={()=>{historyOpen=true;moreActionsOpen=false;}}>◷ <span>Historique des opérations</span></button>
                <button role="menuitem" onclick={()=>{openRecycleBin();moreActionsOpen=false;}}>♲ <span>Ouvrir la corbeille</span></button>
                <button role="menuitem"  onclick={()=>{toggleFavorite();moreActionsOpen=false;}} class={{ "menu-active": isFavorite() }}>{isFavorite()?"★":"☆"} <span>{isFavorite()?"Retirer des favoris":"Ajouter aux favoris"}</span></button>
                <button role="menuitem"  onclick={()=>{showHidden=!showHidden;refresh();moreActionsOpen=false;}} class={{ "menu-active": showHidden }}>◉ <span>{showHidden?"Masquer les fichiers cachés":"Afficher les fichiers cachés"}</span><kbd>Alt+H</kbd></button>
                {#if splitOpen&&selectedEntry?.isDir}<button role="menuitem" onclick={()=>{navigateSecondary(selectedEntry.path);moreActionsOpen=false;}}>→ <span>Ouvrir dans le panneau 2</span></button>{/if}
              </div>
            {/if}
          </div>
          <div class="view-switch" role="group" aria-label="Mode d’affichage"><button  aria-pressed={view==="list"} onclick={()=>view="list"} title="Vue liste" class={{ active: view==="list" }}>☷</button><button  aria-pressed={view==="grid"} onclick={()=>view="grid"} title="Vue grille" class={{ active: view==="grid" }}>▦</button></div>
        </div>
      </div>

      <div class="summary-strip">
        <div class="summary-item"><b>{visibleEntries.length}</b><span>éléments</span></div>{#if selectedCount}<span class="selection-count">{selectedCount} sélectionné(s)</span><button class="clear-selection" onclick={copySelectedPaths}>Copier chemins</button><button class="clear-selection" onclick={()=>{selectedPaths=new Set();selected="";}}>Effacer</button>{/if}<i></i>
        <div class="summary-item"><b>{foldersCount}</b><span>dossiers</span></div><i></i>
        <div class="summary-item"><b>{filesCount}</b><span>fichiers</span></div>
        {#if filter}<span class="filter-state">Filtre actif : {filter}</span>{/if}
        {#if busy}<span class="loading-label"><span class="spinner"></span>Lecture…</span>{/if}
      </div>

      {#if operationQueue.length}
        <section class="operation-queue">
          <div class="queue-heading"><div><b>FILE D’OPÉRATIONS</b><span>{operationQueue.filter(op=>op.status==="waiting"||op.status==="running").length} en attente · {operationQueue.filter(op=>op.status==="done").length} terminée(s)</span></div><div><button onclick={()=>queueOpen=!queueOpen}>{queueOpen?"Réduire":"Afficher"}</button><button onclick={clearFinishedOperations}>Nettoyer</button></div></div>
          {#if queueOpen}<div class="queue-items">
            {#each operationQueue as op (op.id)}
              <div class="queue-item transfer-item">
                <div class="transfer-top"><span   class={{ "queue-error": op.status==="error", "queue-done": op.status==="done" }}>{op.status==="waiting"?"EN ATTENTE":op.status==="running"?(op.paused?"EN PAUSE":"EN COURS"):op.status==="done"?"TERMINÉ":"ERREUR"}</span><b>{op.kind==="mkdir"?"Créer dossier":op.kind==="rename"?"Renommer":op.kind==="copy"?"Copier":op.kind==="move"?"Déplacer":"Corbeille"}</b><small>{op.name??op.source.split(/[\\\\/]/).pop()}</small>
                  {#if op.kind==="copy"||op.kind==="move"}
                    {#if op.status==="running"}<button class="transfer-control" onclick={()=>controlTransfer(op.id,op.paused?"resume":"pause")}>{op.paused?"Reprendre":"Pause"}</button><button class="transfer-control cancel" onclick={()=>controlTransfer(op.id,"cancel")}>Annuler</button>{/if}
                  {/if}
                </div>
                {#if op.kind==="copy"||op.kind==="move"}
                  <div class="transfer-progress"><div style:width={(op.progress??0)+"%"}></div></div>
                  <div class="transfer-meta"><span>{op.phase==="scanning"?"Analyse des fichiers…":op.transferred!==undefined?formatSize(op.transferred):"Préparation"}{op.phase!=="scanning"?" / "+(op.total!==undefined?formatSize(op.total):"—")+" · "+(op.progress??0).toFixed(1)+"%":""}</span><span>{op.speed?formatRate(op.speed):""}{op.speed&&op.total&&op.transferred!==undefined?" · reste "+formatDuration(((op.total-op.transferred)/op.speed)*1000):""}</span></div>
                  {#if op.currentFile}<small class="transfer-current" title={op.currentFile}>{op.currentFile}</small>{/if}
                {/if}
                {#if op.status==="error"}<small class="transfer-error">{op.message}</small>{/if}
              </div>
            {/each}
          </div>{/if}
        </section>
      {/if}
      {#if error}<div class="error-banner"><span>!</span><div><b>Impossible d'ouvrir cet emplacement</b><small>{error}</small></div><button onclick={()=>error=""}>×</button></div>{/if}

      {#if view==="list"}
        <section class="list-view">
          <div class="table-head">
            <button class="col-name" onclick={()=>toggleSort("name")}>NOM <span>{sortBy==="name"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-type" onclick={()=>toggleSort("type")}>TYPE <span>{sortBy==="type"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-size" onclick={()=>toggleSort("size")}>TAILLE <span>{sortBy==="size"?(ascending?"↑":"↓"):"↕"}</span></button>
            <button class="col-date" onclick={()=>toggleSort("modified")}>MODIFICATION <span>{sortBy==="modified"?(ascending?"↑":"↓"):"↕"}</span></button>
          </div>
          <div class="file-scroll" role="region" aria-label="Zone de dépôt des fichiers" ondragover={(e)=>e.preventDefault()} ondrop={(e)=>dropInto(e,currentPath)}>
            {#if visibleEntries.length===0}<div class="empty-state"><div class="empty-icon">⌕</div><b>{filter?"Aucun résultat":"Dossier vide"}</b><span>{filter?"Modifie ton filtre pour afficher des éléments.":"Aucun élément dans cet emplacement."}</span></div>{/if}
            {#each visibleEntries as entry (entry.path)}
              <button class={["file-row", { selected: selectedPaths.has(entry.path) }]} draggable="true" ondragstart={(e)=>e.dataTransfer?.setData("text/plain",entry.path)}  data-path={entry.path} onclick={(e)=>selectEntry(entry,e)} ondblclick={()=>entry.isDir&&navigate(entry.path)} oncontextmenu={(e)=>openExtensionContextMenu(e,entry)}>
                <span class="file-cell-name"><span class={["file-type-icon", { folder: entry.isDir }]} >{entry.isDir?"▰":fileGlyph(entry.name)}</span><span class="file-label">{entry.name}</span>{#if entry.isHidden}<span class="hidden-tag">MASQUÉ</span>{/if}</span>
                <span class="file-cell-type">{entry.isDir?"Dossier":fileType(entry.name)}</span><span class="file-cell-size">{formatSize(entry.size)}</span><span class="file-cell-date">{formatDate(entry.modified)}</span>
              </button>
            {/each}
          </div>
        </section>
      {:else}
        <section class="grid-view" role="region" aria-label="Zone de dépôt en grille" ondragover={(e)=>e.preventDefault()} ondrop={(e)=>dropInto(e,currentPath)}>
          {#if visibleEntries.length===0}<div class="empty-state"><div class="empty-icon">⌕</div><b>Aucun élément</b><span>Ce dossier ne contient aucun résultat.</span></div>{/if}
          {#each visibleEntries as entry (entry.path)}
            <button class={["grid-card", { selected: selectedPaths.has(entry.path) }]} draggable="true" ondragstart={(e)=>e.dataTransfer?.setData("text/plain",entry.path)}  data-path={entry.path} onclick={(e)=>selectEntry(entry,e)} ondblclick={()=>entry.isDir&&navigate(entry.path)} oncontextmenu={(e)=>openExtensionContextMenu(e,entry)}>
              <div class={["grid-card-icon", { folder: entry.isDir }]} >{entry.isDir?"▰":fileGlyph(entry.name)}</div><span class="grid-card-name">{entry.name}</span><small>{entry.isDir?"Dossier":formatSize(entry.size)}</small>
            </button>
          {/each}
        </section>
      {/if}
      <footer class="statusbar"><span>{visibleEntries.length} élément(s)</span><span>{selectedCount?selectedCount+" sélection(s) · "+(selectedEntry?.name??""):"Aucune sélection"}</span><span class="status-spacer"></span><span>{density==="dense"?"Dense":density==="compact"?"Compact":"Confortable"}</span><span>{view==="list"?"Liste":"Grille"}</span></footer>
    </main>

    {#if splitOpen}
      <div class={["secondary-resize-handle", { dragging: secondaryResizing }]}  role="separator" aria-label="Redimensionner le panneau secondaire" aria-orientation="vertical" onpointerdown={startSecondaryResize} ondblclick={()=>secondaryWidth=380}></div>
      <section class="secondary-workspace" style="width:{secondaryWidth}px;flex:0 0 {secondaryWidth}px">
        <div class="secondary-heading">
          <div class="secondary-title"><span class="secondary-indicator"></span><b>PANNEAU 2</b><small>{secondaryBusy?"CHARGEMENT":visibleSecondaryEntries.length+" ÉLÉMENTS"}</small></div>
          <div class="secondary-actions"><button title="Dossier parent" onclick={()=>{const p=secondaryPath.replace(/[\\/]+$/,"");const i=Math.max(p.lastIndexOf("\\"),p.lastIndexOf("/"));if(i>=0)navigateSecondary(p.slice(0,i+1));}}>↑</button><button title="Actualiser" onclick={()=>navigateSecondary(secondaryPath)}>↻</button><button title="Fermer le panneau" onclick={()=>splitOpen=false}>×</button></div>
        </div>
        <div class="secondary-address"><input aria-label="Chemin du panneau secondaire" bind:value={secondaryAddress} onkeydown={(e)=>e.key==="Enter"&&navigateSecondary(secondaryAddress)} spellcheck="false"/><button onclick={()=>navigateSecondary(secondaryAddress)}>Ouvrir</button></div>
        <div class="secondary-current">{folderName(secondaryPath)}</div>
        <div class="secondary-list" role="region" aria-label="Zone de dépôt du panneau secondaire" ondragover={(e)=>e.preventDefault()} ondrop={(e)=>dropInto(e,secondaryPath)}>
          {#if secondaryBusy}<div class="secondary-empty">Lecture du dossier…</div>
          {:else if visibleSecondaryEntries.length===0}<div class="secondary-empty">Aucun élément</div>
          {:else}
            {#each visibleSecondaryEntries as entry (entry.path)}
              <button class={["secondary-entry", { chosen: secondarySelected===entry.path }]} draggable="true" ondragstart={(e)=>e.dataTransfer?.setData("text/plain",entry.path)}  onclick={()=>secondarySelected=entry.path} ondblclick={()=>entry.isDir&&navigateSecondary(entry.path)} oncontextmenu={(e)=>{e.preventDefault();if(entry.isDir)openInOtherPane(entry);}}>
                <span  class={{ folder: entry.isDir }}>{entry.isDir?"▰":fileGlyph(entry.name)}</span><span>{entry.name}</span><small>{entry.isDir?"DOSSIER":formatSize(entry.size)}</small>
              </button>
            {/each}
          {/if}
        </div>
        <div class="secondary-footer"><span>{secondarySelectedEntry?.name??"Aucune sélection"}</span><button disabled={!secondarySelectedEntry?.isDir} onclick={()=>secondarySelectedEntry&&navigate(secondarySelectedEntry.path)} title="Ouvrir dans le panneau principal">← Ouvrir à gauche</button></div>
      </section>
    {/if}

    {#if detailsOpen}
      <div class={["details-resize-handle", { dragging: detailsResizing }]}  role="separator" aria-label="Redimensionner l’inspecteur" aria-orientation="vertical" onpointerdown={startDetailsResize} ondblclick={()=>detailsWidth=252}></div>
      <aside class="details-sidebar" style="width:{detailsWidth}px">
        <div class="pane-heading"><span>INSPECTEUR</span><button class="subtle-button" onclick={()=>detailsOpen=false}>›</button></div>
        {#if selectedEntry}
          <div class="inspector-content">
            <div class={["preview-tile", { folder: selectedEntry.isDir }]} >{selectedEntry.isDir?"▰":fileGlyph(selectedEntry.name)}</div>
            <div class="inspector-name">{selectedEntry.name}</div><div class="inspector-kind">{selectedEntry.isDir?"Dossier":fileType(selectedEntry.name)}</div>
            {#if !selectedEntry.isDir}
              <div class="inspector-preview" aria-live="polite">
                {#if previewLoading}<div class="preview-state"><span class="preview-spinner"></span><span>Chargement de l’aperçu…</span></div>
                {:else if previewError}<div class="preview-state preview-failure">{previewError}</div>
                {:else if previewData?.kind==="image"}<img class="preview-image" src={"data:"+previewData.mime+";base64,"+previewData.content} alt={"Aperçu de "+selectedEntry.name}/>
                {:else if previewData?.kind==="pdf"}<iframe class="preview-pdf" src={"data:application/pdf;base64,"+previewData.content} title={"Aperçu PDF : "+selectedEntry.name}></iframe>
                {:else if previewData?.kind==="video"}<video class="preview-video" controls preload="metadata"><source src={"data:"+previewData.mime+";base64,"+previewData.content} type={previewData.mime}/></video>
                {:else if previewData?.kind==="audio"}<div class="preview-audio"><div class="preview-media-icon">♫</div><audio controls preload="metadata"><source src={"data:"+previewData.mime+";base64,"+previewData.content} type={previewData.mime}/></audio></div>
                {:else if previewData?.kind==="text"}<pre class="preview-code">{previewData.content}</pre>
                {:else if previewData}<div class="preview-state"><b>Aperçu indisponible</b><span>{previewData.message}</span></div>
                {:else}<div class="preview-state">Aucun aperçu disponible.</div>{/if}
              </div>
            {/if}
            <div class="inspector-divider"></div>
            <div class="detail-group"><span class="detail-label">EMPLACEMENT</span><p>{selectedEntry.path}</p></div>
            <div class="detail-group"><span class="detail-label">TYPE</span><p>{selectedEntry.isDir?"Dossier":fileType(selectedEntry.name)}</p></div>
            <div class="detail-group"><span class="detail-label">TAILLE</span><p>{formatSize(selectedEntry.size)}</p></div>
            <div class="detail-group"><span class="detail-label">MODIFICATION</span><p>{formatDate(selectedEntry.modified)}</p></div>
            <div class="detail-group"><span class="detail-label">ATTRIBUT</span><p>{selectedEntry.isHidden?"Masqué":"Standard"}</p></div>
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
    <button type="button" class="settings-backdrop" aria-label="Fermer les raccourcis" onclick={()=>shortcutsOpen=false}></button>
    <section class="settings-panel shortcut-panel">
      <div class="settings-title"><div><div class="eyebrow">PRODUCTIVITÉ</div><h2>Raccourcis clavier</h2></div><button class="subtle-button" onclick={()=>shortcutsOpen=false}>×</button></div>
      <div class="shortcut-list">
        {#each [["Alt + ←","Précédent"],["Alt + →","Suivant"],["Alt + ↑","Dossier parent"],["Alt + H","Afficher / masquer les fichiers cachés"],["Bouton souris arrière","Précédent"],["Bouton souris avant","Suivant"],["Ctrl + L","Barre d’adresse"],["Ctrl + E / Ctrl + F / F3","Recherche dans le dossier"],["F5 / Ctrl + R","Actualiser"],["Ctrl + T","Nouvel onglet"],["Ctrl + W","Fermer l’onglet"],["Ctrl + Tab","Onglet suivant"],["Ctrl + Maj + Tab","Onglet précédent"],["Ctrl + 1 à 9","Activer un onglet"],["Ctrl + Maj + P","Double panneau"],["Ctrl + Maj + E","Déployer le chemin dans l’arborescence"],["Ctrl + Maj + F","Recherche globale indexée"],["Ctrl + Maj + X","Ouvrir le gestionnaire d’extensions"],["Alt + Entrée","Afficher l’inspecteur"],["F1","Afficher les raccourcis"],["Ctrl + A","Tout sélectionner"],["Ctrl + C / Ctrl + X","Copier / couper les fichiers"],["Ctrl + V","Coller dans le dossier courant"],["F2","Renommer"],["Ctrl + Maj + N","Nouveau dossier"],["Suppr","Mettre à la corbeille"],["↑ / ↓","Déplacer la sélection et actualiser l’aperçu"],["Maj + ↑ / ↓","Étendre la sélection"],["Entrée","Ouvrir le dossier sélectionné"],["Échap","Effacer / fermer"] ] as item}
          <div class="shortcut-row"><kbd>{item[0]}</kbd><span>{item[1]}</span></div>
        {/each}
      </div>
      {#if extensionPacks.some(p=>p.enabled&&p.commands.some(c=>c.shortcut))}
        <div class="shortcut-list extension-shortcuts">
          <div class="eyebrow">RACCOURCIS DES COMMANDES PERSONNALISÉES</div>
          {#each extensionPacks.filter(p=>p.enabled) as pack}
            {#each pack.commands.filter(c=>c.shortcut) as command}
              <div class="shortcut-row"><kbd>{command.shortcut}</kbd><span>{command.name}</span></div>
            {/each}
          {/each}
        </div>
      {/if}
      <div class="settings-note">Les suppressions passent par la corbeille Windows. Les transferts peuvent s’exécuter en parallèle selon la limite configurée ; les erreurs restent visibles dans la file.</div>
    </section>
  {/if}
  {#if globalSearchOpen}
    <button type="button" class="settings-backdrop" aria-label="Fermer la recherche" onclick={()=>globalSearchOpen=false}></button>
    <section class="settings-panel global-search-panel">
      <div class="settings-title"><div><div class="eyebrow">MRS SEARCH ENGINE</div><h2>Recherche globale</h2></div><button class="subtle-button" onclick={()=>globalSearchOpen=false}>×</button></div>
      <div class="search-index-block">
        <div class="search-block-heading"><b>1 · INDEXER LES EMPLACEMENTS</b><span>{indexCount.toLocaleString("fr-FR")} éléments en mémoire</span></div>
        <div class="index-roots">{#each drives as drive}<label><input type="checkbox" checked={selectedIndexRoots.includes(drive)} onchange={(e)=>selectedIndexRoots=e.currentTarget.checked?[...selectedIndexRoots,drive]:selectedIndexRoots.filter(x=>x!==drive)}/><span>{drive}</span></label>{/each}</div>
        <label class="index-hidden-option"><input type="checkbox" bind:checked={includeHiddenInIndex}/> Inclure les éléments masqués</label>
        <button class="search-primary" disabled={indexing||selectedIndexRoots.length===0} onclick={startIndexing}>{indexing?"Indexation en cours…":"Construire / actualiser l’index"}</button>
        {#if indexing||indexProgress.phase==="completed"}
          <div class="index-progress"><div><span>{indexProgress.scanned.toLocaleString("fr-FR")} éléments parcourus</span><span>{indexProgress.errors} erreurs ignorées</span></div><div class="transfer-progress index-indeterminate"><div></div></div>{#if indexProgress.currentPath}<small title={indexProgress.currentPath}>{indexProgress.currentPath}</small>{/if}</div>
        {/if}
      </div>
      <div class="search-index-block">
        <div class="search-block-heading"><b>2 · RECHERCHER DANS L’INDEX</b><span>Jusqu’à 1 000 résultats</span></div>
        <input class="global-search-input" placeholder="Nom, partie du nom ou chemin…" bind:value={searchQuery} onkeydown={(e)=>e.key==="Enter"&&runGlobalSearch()}/>
        <div class="search-filter-grid"><label>Extension<input placeholder="pdf, png, rs…" bind:value={searchExtension}/></label><label>Type<select bind:value={searchKind}><option value="all">Tous</option><option value="files">Fichiers</option><option value="folders">Dossiers</option></select></label><label>Taille min. (Mo)<input type="number" min="0" placeholder="Aucune" bind:value={searchMinSize}/></label><label>Taille max. (Mo)<input type="number" min="0" placeholder="Aucune" bind:value={searchMaxSize}/></label></div>
        <button class="search-primary" disabled={indexing||indexCount===0} onclick={runGlobalSearch}>Rechercher</button>
      </div>
      {#if searchPerformed}
        <div class="search-results-heading"><b>{searchResults.length.toLocaleString("fr-FR")} résultat(s)</b><span>Tri : correspondance du nom puis ordre alphabétique</span></div>
        <div class="global-search-results">{#each searchResults as item (item.path)}
          <button class="global-search-result" onclick={()=>openSearchResult(item)}><span  class={{ folder: item.isDir }}>{item.isDir?"▰":"▤"}</span><span class="global-search-result-copy"><b>{item.name}</b><small>{item.path}</small></span><em>{item.isDir?"Dossier":formatSize(item.size)}</em></button>
        {/each}{#if searchResults.length===0}<div class="inspector-empty"><b>Aucun résultat</b><span>Essaie un autre terme ou élargis les filtres.</span></div>{/if}</div>
      {/if}
      <div class="settings-note">Index temporaire en mémoire : il est reconstruit après le redémarrage de l’application. Les dossiers système et dépôts volumineux courants sont ignorés pour éviter un index inutilement lourd.</div>
    </section>
  {/if}
  {#if historyOpen}
    <button type="button" class="settings-backdrop" aria-label="Fermer l’historique" onclick={()=>historyOpen=false}></button>
    <section class="settings-panel history-panel">
      <div class="settings-title"><div><div class="eyebrow">ACTIVITÉ LOCALE</div><h2>Historique des opérations</h2></div><button class="subtle-button" onclick={()=>historyOpen=false}>×</button></div>
      {#if operationHistory.length===0}<div class="inspector-empty"><b>Aucune opération enregistrée</b><span>Les opérations terminées apparaîtront ici.</span></div>{:else}
        <div class="history-list">{#each operationHistory as item (item.id)}
          <div class="history-row"><div class="history-copy"><b>{item.kind==="mkdir"?"Dossier créé":item.kind==="rename"?"Élément renommé":item.kind==="copy"?"Élément copié":item.kind==="move"?"Élément déplacé":"Élément mis à la corbeille"}</b><span>{item.label}</span><small>{new Date(item.timestamp).toLocaleString()}</small></div>{#if item.undone}<span class="history-undone">ANNULÉ</span>{:else if item.undoable}<button class="transfer-control" onclick={()=>undoHistory(item)}>Annuler</button>{/if}</div>
        {/each}</div>
      {/if}
      <div class="settings-note">Historique conservé localement sur cet ordinateur. Certaines opérations externes ou déjà modifiées peuvent ne plus être annulables.</div>
    </section>
  {/if}
  {#if recycleOpen}
    <button type="button" class="settings-backdrop" aria-label="Fermer la corbeille" onclick={()=>recycleOpen=false}></button>
    <section class="settings-panel history-panel">
      <div class="settings-title"><div><div class="eyebrow">ÉLÉMENTS SUPPRIMÉS</div><h2>Corbeille Windows</h2></div><button class="subtle-button" onclick={()=>recycleOpen=false}>×</button></div>
      {#if recycleEntries.length===0}<div class="inspector-empty"><b>Corbeille vide</b><span>Aucun élément disponible pour la restauration.</span></div>{:else}
        <div class="history-list">{#each recycleEntries as item (item.id)}
          <div class="history-row"><div class="history-copy"><b>{item.name}</b><span>{item.originalPath}</span><small>{item.deletedAt>0?new Date(item.deletedAt*1000).toLocaleString():"Date inconnue"}</small></div><button class="transfer-control" onclick={()=>restoreRecycleEntry(item)}>Restaurer</button></div>
        {/each}</div>
      {/if}
      <button class="action-button" onclick={openRecycleBin}>Actualiser la corbeille</button>
    </section>
  {/if}
  {#if contextMenu}
    <button type="button" class="context-dismiss" aria-label="Fermer le menu contextuel" onclick={()=>contextMenu=null} oncontextmenu={(e)=>{e.preventDefault();contextMenu=null;}}></button>
    <div class="extension-context-menu" style:left={contextMenu.x+"px"} style:top={contextMenu.y+"px"}>
      <div class="extension-context-heading">COMMANDES MRS</div>
      {#each extensionPacks.filter(p=>p.enabled) as pack}
        {#each pack.commands.filter(c=>canRunExtensionCommand(c,selectedEntry)) as command}
          <button onclick={()=>runExtensionCommand(command)}>{command.name}</button>
        {/each}
      {/each}
      {#if !extensionPacks.some(p=>p.enabled&&p.commands.some(c=>canRunExtensionCommand(c,selectedEntry)))}<small>Aucune commande compatible</small>{/if}
    </div>
  {/if}
  {#if profilesOpen}
    <button type="button" class="settings-backdrop" aria-label="Fermer les profils" onclick={()=>profilesOpen=false}></button>
    <section class="settings-panel profiles-panel">
      <div class="settings-title"><div><div class="eyebrow">MRS WORKSPACES</div><h2>Profils de travail</h2></div><button class="subtle-button" onclick={()=>profilesOpen=false}>×</button></div>
      <div class="profile-active-line"><span>PROFIL ACTIF</span><b>{workspaceProfiles.find(p=>p.id===activeProfileId)?.name||"Personnalisé"}</b></div>
      <div class="profile-list">
        {#each workspaceProfiles as profile (profile.id)}
          <article  class={["profile-card", { "profile-selected": activeProfileId===profile.id }]}>
            <div class="profile-card-top"><div><b>{profile.name}</b><small>{profile.description}</small></div>{#if profile.builtIn}<span class="profile-shortcut">{profile.shortcut}</span>{:else}<span class="profile-custom-tag">PERSONNALISÉ</span>{/if}</div>
            <div class="profile-card-actions"><button class="extension-run" onclick={()=>applyWorkspaceProfile(profile)}>{activeProfileId===profile.id?"Profil actif":"Appliquer"}</button><button class="extension-run" onclick={()=>duplicateWorkspaceProfile(profile)}>Dupliquer</button>{#if !profile.builtIn}<button class="extension-remove" onclick={()=>deleteWorkspaceProfile(profile.id)}>×</button>{/if}</div>
          </article>
        {/each}
      </div>
      <div class="settings-section">
        <div class="settings-label">CRÉER UN PROFIL DEPUIS L’ESPACE ACTUEL</div>
        <input class="extension-input" maxlength="48" placeholder="Nom du profil" bind:value={profileNameDraft}/>
        <input class="extension-input" maxlength="140" placeholder="Description (facultative)" bind:value={profileDescriptionDraft}/>
        <button class="search-primary" disabled={!profileNameDraft.trim()||workspaceProfiles.length>=45} onclick={createWorkspaceProfile}>＋ Enregistrer l’espace actuel comme profil</button>
        {#if workspaceProfiles.find(p=>p.id===activeProfileId&&!p.builtIn)}
          <button class="extension-run" onclick={updateActiveProfile}>Enregistrer les modifications du profil actif</button>
        {:else}
          <div class="settings-note">Pour modifier un profil intégré, duplique-le puis enregistre tes changements dans la copie.</div>
        {/if}
      </div>
      <div class="extension-transfer"><button class="extension-run" onclick={exportWorkspaceProfiles}>Exporter les profils JSON</button><label class="extension-run">Importer des profils<input type="file" accept=".json,application/json" hidden onchange={importWorkspaceProfiles}/></label></div>
      {#if profileImportError}<div class="settings-note profile-error" role="alert">{profileImportError}</div>{/if}
      {#if error}<div class="settings-note profile-error" role="status">{error}</div>{/if}
      <div class="settings-note">Raccourcis intégrés : Ctrl+Alt+1 Développement · 2 Gaming · 3 Création · 4 Administration. Les profils personnalisés mémorisent la disposition, les panneaux, les commandes, les raccourcis, les favoris et les réglages de transfert.</div>
    </section>
  {/if}
  {#if extensionsOpen}
    <button type="button" class="settings-backdrop" aria-label="Fermer les extensions" onclick={()=>extensionsOpen=false}></button>
    <section class="settings-panel extensions-panel">
      <div class="settings-title"><div><div class="eyebrow">MRS EXTENSION HUB</div><h2>Extensions & commandes</h2></div><button class="subtle-button" onclick={()=>extensionsOpen=false}>×</button></div>
      <div class="extension-intro">Active uniquement les outils dont tu as besoin. Les extensions actuelles sont déclaratives : elles utilisent les actions sécurisées de MRS Explorer et n’exécutent pas de code arbitraire.</div>
      <div class="extension-transfer"><button class="extension-run" onclick={exportExtensions}>Exporter mes extensions JSON</button><label class="extension-run">Importer JSON<input type="file" accept=".json,application/json" hidden onchange={importExtensions}/></label></div>
      <div class="extension-command-list">
        {#each extensionPacks as pack (pack.id)}
          <article class="extension-pack">
            <div class="extension-pack-head"><div><b>{pack.name}</b><small>{pack.description}</small></div><button  class={["toggle", { "toggle-on": pack.enabled }]} onclick={()=>toggleExtension(pack.id)}>{pack.enabled?"ACTIVÉ":"DÉSACTIVÉ"}</button></div>
            {#each pack.commands as command (command.id)}
              <div class="extension-command"><span>{command.name}<small class="extension-command-meta">{command.steps?.length??1} étape(s) · {command.shortcut||"sans raccourci"} · {command.condition||"any"}</small></span><button class="extension-run" disabled={!pack.enabled} onclick={()=>runExtensionCommand(command)}>Exécuter ↗</button>{#if !pack.builtIn}<button class="extension-remove" title="Supprimer la commande" onclick={()=>removeExtensionCommand(command.id)}>×</button>{/if}</div>
            {/each}
          </article>
        {/each}
      </div>
      <div class="settings-section">
        <div class="settings-label">CRÉER UNE COMMANDE PERSONNALISÉE</div>
        <input class="extension-input" placeholder="Nom du groupe (facultatif)" bind:value={extensionName}/>
        <input class="extension-input" placeholder="Nom de la commande" bind:value={extensionCommandName}/>
        <div class="extension-field-label">ACTION À AJOUTER À LA CHAÎNE</div>
        <select class="extension-input" bind:value={extensionAction}>
          <option value="copy-path">Copier le chemin sélectionné</option><option value="open-parent">Ouvrir le dossier parent</option><option value="search-current">Ouvrir la recherche globale</option><option value="toggle-hidden">Afficher / masquer les éléments cachés</option><option value="toggle-inspector">Afficher / masquer l’inspecteur</option><option value="toggle-split">Basculer le double panneau</option><option value="refresh">Actualiser le dossier</option>
        </select>
        <button class="extension-run" onclick={addExtensionStep}>＋ Ajouter cette étape à la chaîne</button>
        {#if extensionSteps.length}<div class="extension-steps">{#each extensionSteps as step,i}<div><span>{i+1}. {step}</span><button class="extension-remove" onclick={()=>removeExtensionStep(i)}>×</button></div>{/each}</div>{/if}
        <div class="extension-field-label">CONDITION D’EXÉCUTION</div>
        <select class="extension-input" bind:value={extensionCondition}><option value="any">Tous les éléments</option><option value="file">Fichiers uniquement</option><option value="folder">Dossiers uniquement</option></select>
        <input class="extension-input" placeholder="Extension ciblée (ex. rs, pdf) · facultatif" bind:value={extensionFilter}/>
        <div class="extension-field-label">RACCOURCI (ex. Ctrl+Alt+K)</div>
        <input class="extension-input" placeholder="Ctrl+Alt+K" bind:value={extensionShortcut}/>
        <button class="search-primary" onclick={addExtensionCommand}>＋ Créer la commande</button>
      </div>
      <div class="settings-note">Les commandes et leur état sont sauvegardés localement. Raccourci : Ctrl + Maj + X. Les extensions externes exécutables et les téléchargements de code ne sont volontairement pas activés dans cette première version.</div>
    </section>
  {/if}
  {#if settingsOpen}
    <button type="button" class="settings-backdrop" aria-label="Fermer les paramètres" onclick={()=>settingsOpen=false}></button>
    <section class="settings-panel">
      <div class="settings-title"><div><div class="eyebrow">ESPACE DE TRAVAIL</div><h2>Personnalisation</h2></div><button class="subtle-button" onclick={()=>settingsOpen=false}>×</button></div>
      <div class="settings-section"><div class="settings-label">PRÉRÉGLAGES DE DISPOSITION</div><div class="preset-grid">{#each presets as preset}<button class="preset-card" onclick={()=>applyPreset(preset.id)}><b>{preset.name}</b><span>{preset.description}</span></button>{/each}</div></div>
      <div class="settings-section"><div class="settings-label">DISPOSITIONS PERSONNALISÉES</div><button class="setting-row" onclick={savePreset}><span>Enregistrer la disposition actuelle</span><span class="toggle toggle-on">＋ AJOUTER</span></button>{#each customPresets as preset}<button class="setting-row" onclick={()=>applyPreset(preset.id)}><span>{preset.name}</span><span class="toggle">CHARGER</span></button>{/each}</div>
      <div class="settings-section"><div class="settings-label">PANNEAUX</div><button class="setting-row" onclick={()=>treeOpen=!treeOpen}><span>Arborescence</span><span  class={["toggle", { "toggle-on": treeOpen }]}>{treeOpen?"VISIBLE":"MASQUÉ"}</span></button><button class="setting-row" onclick={()=>detailsOpen=!detailsOpen}><span>Inspecteur</span><span  class={["toggle", { "toggle-on": detailsOpen }]}>{detailsOpen?"VISIBLE":"MASQUÉ"}</span></button><button class="setting-row" onclick={toggleSplitPane}><span>Double panneau</span><span  class={["toggle", { "toggle-on": splitOpen }]}>{splitOpen?"VISIBLE":"MASQUÉ"}</span></button></div>
      <div class="settings-section"><div class="settings-label">TRANSFERTS SIMULTANÉS</div><div class="segmented">{#each [1,2,3,4] as n}<button  onclick={()=>maxConcurrentTransfers=n} class={{ active: maxConcurrentTransfers===n }}>{n}</button>{/each}</div><div class="settings-note">Nombre maximal d’opérations exécutées en parallèle.</div></div>
      <div class="settings-section"><div class="settings-label">DENSITÉ</div><div class="segmented">{#each ["comfortable","compact","dense"] as d}<button  onclick={()=>density=d as Density} class={{ active: density===d }}>{d==="comfortable"?"Aérée":d==="compact"?"Compacte":"Dense"}</button>{/each}</div></div>
      <div class="settings-section"><div class="settings-label">COULEUR D'ACCENT</div><div class="accent-options">{#each ["blue","violet","green","amber"] as color}<button  class={["accent", { chosen: accent===color, blue: color==="blue", violet: color==="violet", green: color==="green", amber: color==="amber" }]}     onclick={()=>accent=color} aria-label={color}></button>{/each}</div></div>
      <div class="settings-note">Les préférences sont enregistrées automatiquement sur cet ordinateur.</div>
    </section>
  {/if}
</div>

{#snippet TreeBranch(child:Entry,level:number)}
  <div class="tree-item nested" style="--depth:{level}">
    <div class={["tree-row", { current: currentPath.toLowerCase()===child.path.toLowerCase() }]} >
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
