const $ = id => document.getElementById(id);
const esc = value => String(value ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
let state = {projects:[], entries:[]};
let activePage = 'tracker';
let editingEntry = null;
let editingProject = null;
let toastTimer;

async function api(path, method='GET', body){
  const options={method,headers:{'X-Clockify-Local':'1'}};
  if(body !== undefined){options.headers['Content-Type']='application/json';options.body=JSON.stringify(body)}
  const response=await fetch(path,options);
  const data=await response.json();
  if(!response.ok) throw new Error(data.error || 'Request failed');
  return data;
}
function toast(message){$('toast').textContent=message;$('toast').classList.add('show');clearTimeout(toastTimer);toastTimer=setTimeout(()=>$('toast').classList.remove('show'),3500)}
function localKey(date){const d=new Date(date);return `${d.getFullYear()}-${String(d.getMonth()+1).padStart(2,'0')}-${String(d.getDate()).padStart(2,'0')}`}
function localInput(date){const d=new Date(date);return `${localKey(d)}T${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}`}
function seconds(entry){return Math.max(0,Math.round((new Date(entry.end_utc || Date.now())-new Date(entry.start_utc))/1000))}
function hms(n){n=Math.max(0,Math.floor(n));return `${String(Math.floor(n/3600)).padStart(2,'0')}:${String(Math.floor(n%3600/60)).padStart(2,'0')}:${String(n%60).padStart(2,'0')}`}
function hm(n){const m=Math.floor(n/60);return `${Math.floor(m/60)}h ${String(m%60).padStart(2,'0')}m`}
function time(date){return new Date(date).toLocaleTimeString([], {hour:'2-digit',minute:'2-digit'})}
function shortDate(date){return new Date(`${date}T12:00:00`).toLocaleDateString([], {month:'short',day:'numeric'})}
function longDate(date){const today=localKey(new Date()),yesterday=localKey(Date.now()-86400000);return date===today?'Today':date===yesterday?'Yesterday':new Date(`${date}T12:00:00`).toLocaleDateString([], {weekday:'long',month:'long',day:'numeric'})}
function project(id){return state.projects.find(p=>p.id===id)}
function projectOptions(current=''){
  return `<option value="">No project</option>`+state.projects.filter(p=>!p.archived || p.id===Number(current)).map(p=>`<option value="${p.id}">${esc(p.name)}</option>`).join('');
}
function renderSelectors(){
  const timer=$('timer-project').value, entry=$('entry-project').value;
  $('timer-project').innerHTML='<option value="">＋ Project</option>'+state.projects.filter(p=>!p.archived).map(p=>`<option value="${p.id}">${esc(p.name)}</option>`).join('');
  $('entry-project').innerHTML=projectOptions(entry);
  $('timer-project').value=timer;$('entry-project').value=entry;
}
function updateTimer(){
  const running=state.entries.find(e=>e.end_utc===null);
  const button=$('timer-button');
  button.textContent=running?'STOP':'START';button.classList.toggle('running',!!running);
  $('timer-display').textContent=running?hms(seconds(running)):'00:00:00';
  if(running && $('timer-description')!==document.activeElement){$('timer-description').value=running.description}
  if(running){$('timer-project').value=String(running.project_id||'')}
  const weekStart=new Date();weekStart.setHours(0,0,0,0);weekStart.setDate(weekStart.getDate()-(weekStart.getDay()+6)%7);
  $('week-total').textContent=hms(state.entries.filter(e=>new Date(e.start_utc)>=weekStart).reduce((sum,e)=>sum+seconds(e),0));
  button.setAttribute('aria-label',running?'Stop timer':'Start timer');button.title=running?'Stop timer':'Start timer';
  document.querySelectorAll('[data-running-id]').forEach(el=>{const e=state.entries.find(x=>String(x.id)===el.dataset.runningId);if(e)el.textContent=hms(seconds(e))});
}
function renderEntries(){
  const grouped=new Map();
  for(const e of state.entries){const key=localKey(e.start_utc);if(!grouped.has(key))grouped.set(key,[]);grouped.get(key).push(e)}
  if(!state.entries.length){$('entries').innerHTML='<div class="empty">No time tracked yet. Start the timer or add time manually.</div>';return}
  $('entries').innerHTML=[...grouped].map(([date,entries])=>{
    const total=entries.reduce((s,e)=>s+seconds(e),0);
    const rows=entries.map(e=>{
      const p=project(e.project_id),running=!e.end_utc;
      return `<div class="entry-row"><div class="entry-description ${e.description?'':'muted'}" title="${esc(e.description)}">${esc(e.description||'No description')}</div><div class="project-chip">${p?`<i class="project-dot" style="background:${esc(p.color)}"></i>${esc(p.name)}`:'<span class="muted">No project</span>'}</div><div class="entry-time">${time(e.start_utc)} – ${running?'Now':time(e.end_utc)}</div><div class="entry-duration" ${running?`data-running-id="${e.id}"`:''}>${hms(seconds(e))}</div><div class="entry-actions"><button class="icon-button" data-action="continue" data-id="${e.id}" title="Continue">▶</button><button class="icon-button" data-action="edit-entry" data-id="${e.id}" title="Edit">⋯</button></div></div>`
    }).join('');
    return `<div class="date-row"><span>${esc(longDate(date))}</span><span>${hm(total)}</span></div>${rows}`
  }).join('');
}
function filteredEntries(){const from=$('report-from').value,to=$('report-to').value;return state.entries.filter(e=>{const k=localKey(e.start_utc);return k>=from && k<=to})}
function renderReports(){
  const entries=filteredEntries(),total=entries.reduce((s,e)=>s+seconds(e),0);
  const start=new Date(`${$('report-from').value}T12:00:00`),end=new Date(`${$('report-to').value}T12:00:00`);
  const days=Math.max(1,Math.round((end-start)/86400000)+1);
  $('stat-total').textContent=hm(total);$('stat-average').textContent=hm(total/days);
  $('stat-entries').textContent=entries.length;$('stat-projects').textContent=new Set(entries.map(e=>e.project_id).filter(Boolean)).size;
  $('report-entry-count').textContent=`${entries.length} entries`;
  const byDay=new Map();for(const e of entries){const k=localKey(e.start_utc);byDay.set(k,(byDay.get(k)||0)+seconds(e))}
  const dateKeys=[];for(let d=new Date(start),n=0;d<=end && n<366;d.setDate(d.getDate()+1),n++)dateKeys.push(localKey(d));
  const visible=dateKeys.length>31?dateKeys.filter((_,i)=>i%Math.ceil(dateKeys.length/31)===0):dateKeys;
  const max=Math.max(3600,...visible.map(d=>byDay.get(d)||0));
  $('daily-chart').innerHTML=visible.map(d=>`<div class="day-bar-wrap" title="${esc(shortDate(d))}: ${hm(byDay.get(d)||0)}"><div class="day-bar" style="height:${Math.max(2,Math.round((byDay.get(d)||0)/max*175))}px"></div><span class="day-label">${esc(shortDate(d))}</span></div>`).join('')||'<div class="empty">Choose a date range.</div>';
  const byProject=new Map();for(const e of entries){const id=e.project_id||0;byProject.set(id,(byProject.get(id)||0)+seconds(e))}
  $('project-chart').innerHTML=[...byProject].sort((a,b)=>b[1]-a[1]).map(([id,s])=>{const p=project(id);return `<div class="project-report-row"><div class="project-report-label"><span>${esc(p?.name||'No project')}</span><strong>${hm(s)}</strong></div><div class="progress-track"><div class="progress-bar" style="width:${total?Math.round(s/total*100):0}%;background:${esc(p?.color||'#aeb8c0')}"></div></div></div>`}).join('')||'<div class="empty">No time tracked in this range.</div>';
  $('report-entries').innerHTML=entries.map(e=>`<div class="detail-row"><span>${esc(e.description||'No description')}</span><span>${esc(project(e.project_id)?.name||'No project')}</span><span>${esc(shortDate(localKey(e.start_utc)))} · ${time(e.start_utc)}</span><span>${hm(seconds(e))}</span></div>`).join('')||'<div class="empty">No entries in this range.</div>';
}
function renderProjects(){
  const query=$('project-search').value.toLowerCase(),showArchived=$('show-archived').checked;
  const projects=state.projects.filter(p=>(showArchived||!p.archived)&&p.name.toLowerCase().includes(query));
  $('project-count').textContent=`${projects.length} projects`;
  $('projects-list').innerHTML=projects.map(p=>`<div class="project-row"><div class="project-name"><i class="project-dot" style="background:${esc(p.color)}"></i>${esc(p.name)}</div><div class="client">${esc(p.client||'—')}</div><div class="status-pill ${p.archived?'archived':''}">${p.archived?'Archived':'Active'}</div><button class="icon-button" data-action="edit-project" data-id="${p.id}" title="Edit">⋯</button></div>`).join('')||'<div class="empty">No projects found.</div>';
}
function render(){renderSelectors();renderEntries();renderReports();renderProjects();updateTimer()}
async function refresh(){state=await api('/api/state');render()}
function navigate(page){activePage=page;document.querySelectorAll('.page').forEach(el=>el.classList.toggle('hidden',el.id!==`${page}-page`));document.querySelectorAll('.nav-item').forEach(el=>{el.classList.toggle('selected',el.dataset.page===page);el.setAttribute('aria-current',el.dataset.page===page?'page':'false')});if(page==='reports')renderReports()}
function openEntry(entry=null){editingEntry=entry;$('entry-dialog-title').textContent=entry?'Edit time entry':'Add time manually';$('entry-description').value=entry?.description||'';$('entry-project').innerHTML=projectOptions(entry?.project_id);$('entry-project').value=String(entry?.project_id||'');const now=new Date();$('entry-start').value=entry?localInput(entry.start_utc):localInput(now.getTime()-3600000);$('entry-end').value=entry?.end_utc?localInput(entry.end_utc):entry?'':localInput(now);$('entry-end').required=!entry||!!entry.end_utc;$('delete-entry').classList.toggle('hidden',!entry);$('entry-error').textContent='';$('entry-dialog').showModal()}
function openProject(p=null){editingProject=p;$('project-dialog-title').textContent=p?'Edit project':'New project';$('project-name').value=p?.name||'';$('project-client').value=p?.client||'';$('project-color').value=p?.color||'#344b5c';$('project-archived').checked=!!p?.archived;$('archive-label').classList.toggle('hidden',!p);$('project-error').textContent='';$('project-dialog').showModal()}
function setRange(kind){const now=new Date(),start=new Date(now);start.setHours(12,0,0,0);if(kind==='week')start.setDate(now.getDate()-(now.getDay()+6)%7);else start.setDate(1);$('report-from').value=localKey(start);$('report-to').value=localKey(now);renderReports()}
function csvCell(value){let str=String(value??'');if(/^[=+\-@]/.test(str))str="'"+str;return '"'+str.replace(/"/g,'""')+'"'}
function exportCsv(){const rows=[['Description','Project','Start','End','Duration (hours)']];for(const e of filteredEntries())rows.push([e.description,project(e.project_id)?.name||'',new Date(e.start_utc).toLocaleString(),e.end_utc?new Date(e.end_utc).toLocaleString():'Running',(seconds(e)/3600).toFixed(3)]);const blob=new Blob(['\ufeff'+rows.map(r=>r.map(csvCell).join(',')).join('\r\n')],{type:'text/csv;charset=utf-8'});const url=URL.createObjectURL(blob),a=document.createElement('a');a.href=url;a.download=`clockifyREA-${$('report-from').value}-to-${$('report-to').value}.csv`;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000)}

document.querySelectorAll('.nav-item').forEach(b=>b.addEventListener('click',()=>navigate(b.dataset.page)));
document.querySelectorAll('.close-dialog').forEach(b=>b.addEventListener('click',()=>b.closest('dialog').close()));
$('timer-button').addEventListener('click',async()=>{try{if(state.entries.some(e=>!e.end_utc)){await api('/api/timer/stop','POST',{})}else{await api('/api/timer/start','POST',{description:$('timer-description').value,project_id:$('timer-project').value||null})}await refresh()}catch(e){toast(e.message)}});
let timerEditTimeout;
async function saveRunningDetails(){const running=state.entries.find(e=>!e.end_utc);if(!running)return;try{await api(`/api/entries/${running.id}`,'PUT',{description:$('timer-description').value,project_id:$('timer-project').value||null});await refresh()}catch(e){toast(e.message)}}
$('timer-description').addEventListener('input',()=>{clearTimeout(timerEditTimeout);timerEditTimeout=setTimeout(saveRunningDetails,700)});
$('timer-project').addEventListener('change',saveRunningDetails);
$('manual-button').addEventListener('click',()=>openEntry());$('new-project-button').addEventListener('click',()=>openProject());
$('compact-manual').addEventListener('click',()=>openEntry());
$('entries').addEventListener('click',async event=>{const button=event.target.closest('[data-action]');if(!button)return;const entry=state.entries.find(e=>e.id===Number(button.dataset.id));if(!entry)return;if(button.dataset.action==='edit-entry')openEntry(entry);if(button.dataset.action==='continue'){try{await api('/api/timer/start','POST',{description:entry.description,project_id:entry.project_id});await refresh()}catch(e){toast(e.message)}}});
$('entry-form').addEventListener('submit',async event=>{event.preventDefault();try{const start=new Date($('entry-start').value),end=$('entry-end').value?new Date($('entry-end').value):null;if(Number.isNaN(start.getTime())||(!editingEntry&&!end)||end&&end<=start)throw new Error('Choose valid start and end times');const payload={description:$('entry-description').value,project_id:$('entry-project').value||null,start:start.toISOString(),end:end?.toISOString()||null};if(editingEntry)await api(`/api/entries/${editingEntry.id}`,'PUT',payload);else await api('/api/entries','POST',payload);$('entry-dialog').close();await refresh();toast('Time entry saved')}catch(e){$('entry-error').textContent=e.message}});
$('delete-entry').addEventListener('click',async()=>{if(!editingEntry||!confirm('Delete this time entry?'))return;try{await api(`/api/entries/${editingEntry.id}`,'DELETE',{});$('entry-dialog').close();await refresh();toast('Time entry deleted')}catch(e){$('entry-error').textContent=e.message}});
$('project-form').addEventListener('submit',async event=>{event.preventDefault();try{const payload={name:$('project-name').value,client:$('project-client').value,color:$('project-color').value,archived:$('project-archived').checked};if(editingProject)await api(`/api/projects/${editingProject.id}`,'PUT',payload);else await api('/api/projects','POST',payload);$('project-dialog').close();await refresh();toast('Project saved')}catch(e){$('project-error').textContent=e.message}});
$('projects-list').addEventListener('click',event=>{const button=event.target.closest('[data-action="edit-project"]');if(button)openProject(project(Number(button.dataset.id)))});
$('project-search').addEventListener('input',renderProjects);$('show-archived').addEventListener('change',renderProjects);
$('report-from').addEventListener('change',renderReports);$('report-to').addEventListener('change',renderReports);
$('this-week').addEventListener('click',()=>setRange('week'));$('this-month').addEventListener('click',()=>setRange('month'));
$('export-button').addEventListener('click',exportCsv);
function updateWindowMode(){const compact=window.innerWidth<=600;const name=compact?'Expand window':'Compact window';$('window-mode').title=name;$('window-mode').setAttribute('aria-label',name);$('window-mode').dataset.mode=compact?'compact':'expanded'}
$('window-mode').disabled=true;
$('window-mode').title='Resize using the desktop app';
api('/api/window').then(data=>{if(data.desktop){document.body.classList.add('desktop');$('window-mode').disabled=false;updateWindowMode()}}).catch(()=>{});
window.addEventListener('resize',updateWindowMode);
$('window-mode').addEventListener('click',async()=>{try{$('window-mode').disabled=true;await api('/api/window/toggle','POST',{})}catch(e){toast('Could not resize the window')}finally{$('window-mode').disabled=false;updateWindowMode()}});
$('window-minimize').addEventListener('click',()=>api('/api/window/minimize','POST',{}).catch(e=>toast(e.message)));
$('window-close').addEventListener('click',()=>api('/api/window/close','POST',{}).catch(e=>toast(e.message)));
let resizeGesture;
async function flushResize(gesture){
  if(gesture.pending||!gesture.start)return;
  gesture.pending=true;
  try{while(gesture.queued){gesture.queued=false;await api('/api/window/resize','POST',{start:gesture.start,dx:Math.round(gesture.dx),dy:Math.round(gesture.dy),edge:gesture.edge})}}
  catch(e){gesture.queued=false;toast('Could not resize the window')}
  finally{gesture.pending=false}
}
document.querySelectorAll('.window-edge').forEach(handle=>{
  handle.addEventListener('pointerdown',async event=>{
    if(event.button!==0||!document.body.classList.contains('desktop'))return;
    event.preventDefault();handle.setPointerCapture(event.pointerId);
    const gesture={id:event.pointerId,x:event.screenX,y:event.screenY,scale:window.devicePixelRatio||1,dx:0,dy:0,edge:handle.dataset.edge,pending:false,queued:false,start:null};resizeGesture=gesture;
    try{gesture.start=(await api('/api/window')).bounds;flushResize(gesture)}catch(e){toast('Could not resize the window')}
  });
  handle.addEventListener('pointermove',event=>{const gesture=resizeGesture;if(!gesture||gesture.id!==event.pointerId)return;gesture.dx=(event.screenX-gesture.x)*gesture.scale;gesture.dy=(event.screenY-gesture.y)*gesture.scale;gesture.queued=true;flushResize(gesture)});
  handle.addEventListener('pointerup',event=>{const gesture=resizeGesture;if(!gesture||gesture.id!==event.pointerId)return;gesture.dx=(event.screenX-gesture.x)*gesture.scale;gesture.dy=(event.screenY-gesture.y)*gesture.scale;gesture.queued=true;flushResize(gesture);resizeGesture=null;if(handle.hasPointerCapture(event.pointerId))handle.releasePointerCapture(event.pointerId)});
  handle.addEventListener('pointercancel',()=>{resizeGesture=null});
});
setRange('week');refresh().catch(e=>toast('Could not load data: '+e.message));setInterval(updateTimer,1000);setInterval(()=>{if(activePage==='reports')renderReports()},60000);
