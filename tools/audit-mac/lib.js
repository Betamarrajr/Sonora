var SHOT = DIR.replace(/\/ax$/,'')+'/screenshot';
function q(p){ return "'"+p.replace(/'/g,"'\\''")+"'"; }
var LP = se.processes.byName('Logic Pro');
function A(e,n){ try { return e.attributes.byName(n).value(); } catch(x){ return null; } }
function walkMenu(menu){
  var out=[], items=menu.menuItems();
  for (var i=0;i<items.length;i++){
    var mi=items[i], o={};
    try{ o.title=mi.title(); }catch(x){ o.title=null; }
    if (!o.title){ var dd=A(mi,'AXDescription'); if (dd){ o.title=''; o.desc=dd; o.icona=true; } else { o.sep=true; out.push(o); continue; } }
    try{ o.enabled=mi.enabled(); }catch(x){}
    var m=A(mi,'AXMenuItemMarkChar'); if(m) o.mark=m;
    var k=A(mi,'AXMenuItemCmdChar'); if(k){ o.key=k; o.mods=A(mi,'AXMenuItemCmdModifiers'); }
    var g=A(mi,'AXMenuItemCmdGlyph'); if(g) o.glyph=g;
    try{ if (mi.menus.length>0) o.sub=walkMenu(mi.menus[0]); }catch(x){}
    out.push(o);
  }
  return out;
}
function menubar(){ var bi=LP.menuBars[0].menuBarItems(), r=[];
  for (var i=1;i<bi.length;i++){ var o={title:bi[i].title()}; try{o.items=walkMenu(bi[i].menus[0]);}catch(x){o.err=''+x;} r.push(o);} return r; }
function node(e,d,maxd){
  var p={}; try{ p=e.properties(); }catch(x){}
  var o={role:p.role, sub:p.subrole||undefined, title:p.title||undefined, desc:p.description||undefined,
    help:p.help||undefined, value:(p.value===null||p.value===undefined||typeof p.value==='object')?undefined:p.value,
    enabled:p.enabled, pos:p.position, size:p.size};
  if (o.role==='AXSlider'||o.role==='AXValueIndicator'||o.role==='AXIncrementor'){ o.min=A(e,'AXMinValue'); o.max=A(e,'AXMaxValue'); }
  if (d<maxd){ var ch=[]; try{ ch=e.uiElements(); }catch(x){}
    if (ch.length){ o.ch=[]; for (var i=0;i<ch.length;i++) o.ch.push(node(ch[i],d+1,maxd)); } }
  return o;
}
function dumpWindow(idx,maxd){ var w=LP.windows[idx||0]; return {title:w.name(), pos:w.position(), size:w.size(), tree:node(w,0,maxd||40)}; }
function openMenus(){ // menu contestuali / pop-up aperti in questo momento
  var r=[], els=LP.uiElements();
  for (var i=0;i<els.length;i++){ try{ if (els[i].role()==='AXMenu') r.push(walkMenu(els[i])); }catch(x){} }
  return r;
}
function save(name,obj){ write(DIR+'/'+name, JSON.stringify(obj,null,1)); return 'salvato '+name; }
'lib caricata'

var SA = Application.currentApplication(); SA.includeStandardAdditions = true;
// Cattura in /tmp e carica il PNG via HTTP (la cartella WebDAV del Mac non e' affidabile).
function putFile(local, p){ var u=url(p); if(u){ SA.doShellScript('curl -sf --max-time 120 -T '+q(local)+' '+q(u)+' && rm -f '+q(local)); }
  else { SA.doShellScript('mkdir -p '+q(p.replace(/\/[^\/]*$/,''))+'; mv '+q(local)+' '+q(p)); } }
function mkdirs(p){ var u=url(p); if(!u){ SA.doShellScript('mkdir -p '+q(p)); return; }
  var parts=p.slice(ROOT.length).split('/').filter(Boolean), acc=ROOT;
  parts.forEach(function(s){ acc+='/'+s; try{ SA.doShellScript('curl -s --max-time 20 -X MKCOL '+q(url(acc))+' >/dev/null'); }catch(e){} }); }
function crop(name, x, y, w, h){ LP.frontmost = true; delay(0.6);
  var p = SHOT+'/' + name + '.png', t='/tmp/sonora_shot_'+Date.now()+'.png';
  SA.doShellScript('/usr/sbin/screencapture -x -t png -R ' + [x,y,w,h].join(',') + ' ' + q(t));
  mkdirs(p.replace(/\/[^\/]*$/,'')); putFile(t, p);
  return 'png ' + name + ' ' + [x,y,w,h].join(','); }
function winframe(){ var w=LP.windows[0]; return {t:w.name(), p:w.position(), s:w.size()}; }

function findAll(root, pred, acc){ acc=acc||[]; var ch=[]; try{ ch=root.uiElements(); }catch(x){}
  for (var i=0;i<ch.length;i++){ var e=ch[i]; try{ if (pred(e)) acc.push(e); }catch(x){} findAll(e,pred,acc); } return acc; }
function byDesc(root, s){ return findAll(root, function(e){ var d=A(e,'AXDescription'); return d && d.indexOf(s)===0; }); }

function faderScan(win, name){ LP.frontmost=true; var w=win||LP.windows[0];
  var sl=byDesc(w,'cursore volume')[0]; var par=A(sl,'AXParent');
  function db(){ var t=byDesc(par,'livello cursore volume'); return t.length?A(t[0],'AXTitle'):null; }
  function vi(){ var c=sl.uiElements(); return c.length?[c[0].position(),c[0].size()]:null; }
  while (sl.value()<230){ sl.actions.byName('AXIncrement').perform(); delay(0.1); }
  var g=0; while (sl.value()<233 && g<10){ sl.value=233; delay(0.1); g++; }
  var r=[], last=-1, guard=0;
  while (guard<400){ var v=sl.value(); if (v!==last){ r.push([v, db(), vi()]); last=v; } if (v<=0) break; sl.value=0; delay(0.12); guard++; }
  while (sl.value()<170){ sl.actions.byName('AXIncrement').perform(); delay(0.1); }
  g=0; while (sl.value()!==173 && g<10){ sl.value=173; delay(0.1); g++; }
  r.push(['ripristino', sl.value(), db()]);
  return {strip:A(sl,'AXPosition'), slider_size:A(sl,'AXSize'), righe:r};
}

function panSet(sl, target){ var g=0; while (sl.value()!==target && g<300){ var v=sl.value(); if (Math.abs(target-v)>=5) sl.actions.byName(target>v?'AXIncrement':'AXDecrement').perform(); else sl.value=target; delay(0.08); g++; } return sl.value(); }

function localMenus(w){ w=w||LP.windows[0]; var r=[];
  var btns=findAll(w,function(e){ var ro=e.role(); return ro==='AXMenuButton'||ro==='AXPopUpButton'; });
  btns.forEach(function(b){ var ms=[]; try{ ms=b.menus(); }catch(x){}
    if (ms.length) r.push({button:A(b,'AXTitle')||A(b,'AXDescription')||A(b,'AXValue'), pos:A(b,'AXPosition'), size:A(b,'AXSize'), items:walkMenu(ms[0])}); });
  return r; }

function velSlider(){ var w=LP.windows[0]; return findAll(w,function(e){return e.role()==='AXSlider' && A(e,'AXDescription')==='Trasposizione';})[0]; }
function velTest(){ var s=velSlider(); var r=[]; [1.0, 0.0, 0.5].forEach(function(t){ s.value=t; delay(0.3); r.push([t,s.value()]); }); return r; }

function velScan(){ LP.frontmost=true; var s=velSlider(); var g=0;
  while (s.value()>0.005 && g<200){ s.value=0; delay(0.05); g++; }
  var r=[]; mkdirs(SHOT+'/velocity');
  for (var v=1; v<=127; v++){ g=0; while (Math.round(s.value()*127)<v && g<5){ s.value=1; delay(0.08); g++; }
    var cur=Math.round(s.value()*127); delay(0.15);
    SA.doShellScript('/usr/sbin/screencapture -x -t png -R 496,445,41,17 '+q(SHOT+'/velocity/v'+('00'+cur).slice(-3)+'.png'));
    r.push(cur); }
  return r; }

function openLocal(){ // piu' veloce: cerca solo AXMenu aperti dentro i pulsanti menu
  var w=LP.windows[0]; var r=[];
  var btns=findAll(w,function(e){ return e.role()==='AXMenuButton'; });
  btns.forEach(function(b){ var ms=[]; try{ ms=b.menus(); }catch(x){} if (ms.length) r.push({button:A(b,'AXDescription')||A(b,'AXTitle'), pos:A(b,'AXPosition'), items:walkMenu(ms[0])}); });
  return r; }

function byPath(p){ var e=LP.windows[0]; for (var i=0;i<p.length;i++){ e=e.uiElements()[p[i]]; } return e; }
function menuAt(p, name){ var b=byPath(p); var ms=b.menus(); if (!ms.length) return 'nessun menu aperto su '+A(b,'AXDescription');
  var r=[{button:A(b,'AXDescription')||A(b,'AXTitle'), pos:A(b,'AXPosition'), size:A(b,'AXSize'), items:walkMenu(ms[0])}]; save(name, r); return [r[0].button, r[0].items.length]; }

function pluginParams(){ var w=LP.windows[0]; var out=[]; var lab=null;
  (function walk(e){ var ch=[]; try{ ch=e.uiElements(); }catch(x){}
    for (var i=0;i<ch.length;i++){ var c=ch[i], r=c.role();
      if (r==='AXStaticText'){ var v=A(c,'AXValue'); if (v && /:\s*$/.test(v)) lab=v.replace(/:\s*$/,''); }
      else if (r==='AXSlider' && A(c,'AXValueDescription')!==null){ out.push({nome:lab, tipo:'cursore', el:c}); }
      else if (r==='AXCheckBox' && lab && A(c,'AXDescription')==='riquadro'){ out.push({nome:lab, tipo:'casella', el:c}); }
      else if (r==='AXPopUpButton' && lab){ out.push({nome:lab, tipo:'menu', el:c}); }
      walk(c); } })(w);
  return out; }
function testSet(){ var p=pluginParams(); var f=p.filter(function(x){return x.nome==='Low Cut Frequency'})[0].el; var r=[];
  [0,1,2,100,525,1050,0].forEach(function(v){ f.value=v; delay(0.15); r.push([v,f.value(),A(f,'AXValueDescription')]); }); return [p.length, r]; }

function scanParam(name, file){ LP.frontmost=true; var p=pluginParams().filter(function(x){return x.nome===name && x.tipo==='cursore'})[0]; if(!p) return 'non trovato '+name;
  var e=p.el, mn=A(e,'AXMinValue'), mx=A(e,'AXMaxValue'), def=e.value(), defd=A(e,'AXValueDescription'), g=0;
  while (e.value()>mn && g<3000){ e.value=mn; g++; }
  var r=[[e.value(),A(e,'AXValueDescription')]]; g=0;
  while (e.value()<mx && g<3000){ e.value=mx; var v=e.value(); r.push([v,A(e,'AXValueDescription')]); g++; }
  g=0; while (e.value()>def && g<3000){ e.value=def; g++; }
  var out={plugin:'Channel EQ', parametro:name, min:mn, max:mx, default:def, default_testo:defd, ripristinato:e.value(), valori:r};
  save(file, out); return [name, mn, mx, def, defd, r.length]; }

function popupItems(p){ var b=byPath(p); var ms=b.menus(); if(!ms.length) return 'chiuso'; return ms[0].menuItems().map(function(m){return [m.title()||A(m,'AXDescription'),A(m,'AXMenuItemMarkChar'),m.enabled()]}); }

function pluginDump(){ var w=LP.windows[0]; var out=[]; var lab=null;
  (function walk(e){ var ch=[]; try{ ch=e.uiElements(); }catch(x){}
    for (var i=0;i<ch.length;i++){ var c=ch[i], r=c.role();
      if (r==='AXStaticText'){ var v=A(c,'AXValue'); if (v && /:\s*$/.test(v)) lab=v.replace(/:\s*$/,''); }
      else if (lab && r==='AXSlider' && A(c,'AXValueDescription')!==null){ out.push({nome:lab, tipo:'cursore', valore:c.value(), testo:A(c,'AXValueDescription'), min:A(c,'AXMinValue'), max:A(c,'AXMaxValue'), _e:c}); }
      else if (lab && r==='AXCheckBox' && A(c,'AXDescription')==='riquadro'){ out.push({nome:lab, tipo:'casella', valore:c.value()}); }
      else if (lab && r==='AXPopUpButton'){ out.push({nome:lab, tipo:'menu', valore:A(c,'AXValue'), _e:c}); }
      else if (lab && r==='AXRadioButton'){ var last=out[out.length-1]; var t=A(c,'AXTitle')||A(c,'AXDescription');
        if (last && last.nome===lab && last.tipo==='radio'){ last.opzioni.push(t); if (c.value()) last.valore=t; } else out.push({nome:lab, tipo:'radio', opzioni:[t], valore:c.value()?t:null}); }
      walk(c); } })(w);
  return out; }
function strip(p){ return p.map(function(x){ var o={}; for (var k in x) if (k[0]!=='_') o[k]=x[k]; return o; }); }
function scanAll(plugin, file){ LP.frontmost=true; var ps=pluginDump(); var res=[];
  ps.forEach(function(p){ if (p.tipo!=='cursore') return; var e=p._e, mn=p.min, mx=p.max, def=p.valore, g=0;
    while (e.value()>mn && g<5000){ e.value=mn; g++; }
    var r=[[e.value(),A(e,'AXValueDescription')]]; g=0;
    while (e.value()<mx && g<5000){ e.value=mx; r.push([e.value(),A(e,'AXValueDescription')]); g++; }
    g=0; while (e.value()>def && g<5000){ e.value=def; g++; }
    p.scansione=r; p.ripristinato=e.value(); });
  save(file, {plugin:plugin, parametri:strip(ps)}); return [ps.length, ps.filter(function(p){return p.tipo==='cursore'}).length]; }

// versione robusta: si ferma se il valore non cambia (indicatori in sola lettura) e salva dopo ogni parametro
function moveTo(e, t){ var stall=0, last=e.value(), g=0;
  while (e.value()!==t && g<5000 && stall<3){ e.value=t; var v=e.value(); if (v===last) stall++; else { stall=0; last=v; } g++; } return e.value(); }
function scanAll2(plugin, file, skip){ LP.frontmost=true; skip=skip||[]; var ps=pluginDump(); var done=[];
  for (var k=0;k<ps.length;k++){ var p=ps[k]; if (p.tipo!=='cursore' || skip.indexOf(p.nome)>=0) continue; var e=p._e, def=p.valore;
    var a=moveTo(e,p.min); if (a!==p.min){ p.sola_lettura=true; moveTo(e,def); continue; }
    var r=[[e.value(),A(e,'AXValueDescription')]], stall=0, g=0, last=e.value();
    while (e.value()<p.max && g<5000 && stall<3){ e.value=p.max; var v=e.value(); if (v===last){ stall++; continue; } stall=0; last=v; r.push([v,A(e,'AXValueDescription')]); g++; }
    p.scansione=r; p.ripristinato=moveTo(e,def); done.push(p.nome);
    save(file, {plugin:plugin, parametri:strip(ps), completati:done}); }
  return done; }

function pluginDump(){ var w=LP.windows[0]; var wy=w.position()[1]; var out=[]; var lab=null;
  (function walk(e){ var ch=[]; try{ ch=e.uiElements(); }catch(x){}
    for (var i=0;i<ch.length;i++){ var c=ch[i], r=c.role(); var py=null; try{ py=c.position()[1]; }catch(x){}
      var head=(py!==null && py<wy+95);
      if (r==='AXStaticText'){ var v=A(c,'AXValue'); if (!head && v && /:\s*$/.test(v)) lab=v.replace(/:\s*$/,''); }
      else if (!head && lab && r==='AXSlider' && A(c,'AXValueDescription')!==null){ out.push({nome:lab, tipo:'cursore', valore:c.value(), testo:A(c,'AXValueDescription'), min:A(c,'AXMinValue'), max:A(c,'AXMaxValue'), _e:c}); }
      else if (!head && lab && r==='AXCheckBox'){ out.push({nome:lab, tipo:'casella', valore:c.value()}); }
      else if (!head && lab && r==='AXPopUpButton'){ out.push({nome:lab, tipo:'menu', valore:A(c,'AXValue'), _e:c}); }
      else if (!head && lab && r==='AXRadioButton'){ var last=out[out.length-1]; var t=A(c,'AXTitle')||A(c,'AXDescription');
        if (last && last.nome===lab && last.tipo==='radio'){ last.opzioni.push(t); if (c.value()) last.valore=t; } else out.push({nome:lab, tipo:'radio', opzioni:[t], valore:c.value()?t:null}); }
      walk(c); } })(w);
  return out; }

function scanOneSafe(plugin, name, file){ LP.frontmost=true; var p=pluginDump().filter(function(x){return x.nome===name && x.tipo==='cursore'})[0]; if(!p) return 'non trovato';
  var e=p._e, def=p.valore; moveTo(e,p.min); var r=[[e.value(),A(e,'AXValueDescription')]], stall=0, last=e.value(), g=0;
  while (e.value()<p.max && g<5000 && stall<3){ e.value=p.max; var v=e.value(); if (v===last){ stall++; continue; } stall=0; last=v; r.push([v,A(e,'AXValueDescription')]); g++;
    if (g%50===0) save(file,{plugin:plugin, parametro:name, min:p.min, max:p.max, default:def, default_testo:p.testo, parziale:true, valori:r}); }
  var rip=moveTo(e,def); save(file,{plugin:plugin, parametro:name, min:p.min, max:p.max, default:def, default_testo:p.testo, ripristinato:rip, valori:r}); return [name, r.length, rip]; }

function moveTo(e, t){ var stall=0, last=e.value(), g=0;
  while (e.value()!==t && g<6000 && stall<15){ e.value=t; var v=e.value(); if (v===last){ stall++; delay(0.05); } else { stall=0; last=v; } g++; } return e.value(); }

// Editor grafico: porta ogni cursore a 0/25/50/75/100% e salva un PNG 1:1 della finestra a ogni passo
function editorSweep(plugin, names, fracs){ LP.frontmost=true; fracs=fracs||[0,0.25,0.5,0.75,1];
  var w=LP.windows[0], wp=w.position(), ws=w.size(); var dir='editor/'+plugin.replace(/ /g,'');
  mkdirs(SHOT+'/'+dir);
  var sl=findAll(w,function(e){return e.role()==='AXSlider'}); var out=[];
  crop(dir+'/00_default', wp[0],wp[1],ws[0],ws[1]);
  sl.forEach(function(e){ var mn=A(e,'AXMinValue'), mx=A(e,'AXMaxValue'), def=e.value(); var key=mn+'_'+mx+'_'+def; var nome=names[key]; if(!nome) return;
    var rec={nome:nome, min:mn, max:mx, default:def, pos:e.position(), size:e.size(), passi:[]};
    fracs.forEach(function(f){ var t=Math.round(mn+(mx-mn)*f); var v=moveTo(e,t); delay(0.4);
      var fn=dir+'/'+nome.replace(/[^A-Za-z0-9]/g,'')+'_'+Math.round(f*100); crop(fn, wp[0],wp[1],ws[0],ws[1]);
      rec.passi.push({frazione:f, valore:v, testo:A(e,'AXValueDescription'), png:fn+'.png'}); });
    rec.ripristinato=moveTo(e,def); out.push(rec);
    save('../screenshot/'+dir+'/sweep.json', {plugin:plugin, finestra:[wp,ws], parametri:out}); });
  return out.map(function(r){return r.nome+' '+r.ripristinato+'/'+r.default}); }

function setAllFrac(f, skip){ LP.frontmost=true; skip=skip||[]; var ps=pluginDump(); var r=[];
  ps.forEach(function(p){ if (p.tipo!=='cursore' || skip.indexOf(p.nome)>=0 || p.max>100000) return; var t=Math.round(p.min+(p.max-p.min)*f); moveTo(p._e,t); r.push([p.nome,p._e.value(),A(p._e,'AXValueDescription')]); });
  return r; }
function restoreDefaults(file){ LP.frontmost=true; var d=JSON.parse(read(DIR+'/'+file)).parametri; var ps=pluginDump(); var r=[];
  ps.forEach(function(p){ if (p.tipo!=='cursore' || p.max>100000) return; var q=d.filter(function(x){return x.nome===p.nome})[0]; if(!q) return; moveTo(p._e,q.valore); r.push(p.nome+(p._e.value()===q.valore?'':' NON ripristinato '+p._e.value()+'/'+q.valore)); });
  return r.filter(function(x){return x.indexOf('NON')>=0}); }

var CV_SKIP=['Damping Low Shelf Freq','Damping Low Shelf Ratio','Damping Low Shelf Q','Damping Low Peak Freq','Damping Low Peak Ratio','Damping Low Peak Q','Damping High Peak Freq','Damping High Peak Ratio','Damping High Peak Q','Damping High Shelf Freq','Damping High Shelf Ratio','Damping High Shelf Q','Low Cut Freq','Low Cut Q','Low Shelf Freq','Low Shelf Gain','Low Shelf Q','Low Peak Freq','Low Peak Gain','Low Peak Q','High Peak Freq','High Peak Gain','High Peak Q','High Shelf Freq','High Shelf Gain','High Shelf Q','High Cut Freq','High Cut Q'];

function eqEls(){ var w=LP.windows[0]; var m={}; findAll(w,function(e){var r=e.role(); return r==='AXSlider'||r==='AXCheckBox';}).forEach(function(e){ var d=A(e,'AXDescription')||A(e,'AXTitle'); if(d && !m[d]) m[d]=e; }); return m; }
function eqState(set, png){ LP.frontmost=true; var m=eqEls(); var w=LP.windows[0], p=w.position(), s=w.size(); var r={};
  for (var k in set){ var e=m[k]; if(!e){ r[k]='non trovato'; continue; }
    if (e.role()==='AXCheckBox'){ var want=set[k]?1:0; if ((e.value()?1:0)!==want){ e.actions.byName('AXPress').perform(); delay(0.3);} r[k]=e.value(); }
    else { r[k]=moveTo(e,set[k]); } }
  delay(0.5); crop('editor/ChannelEQ/'+png, p[0],p[1],s[0],s[1]); r._png=png; return r; }

// --- aggiunte audit 13 ---
function info(){ var r={};
  r.macos=SA.doShellScript('sw_vers -productVersion');
  r.logic=SA.doShellScript("defaults read '/Applications/Logic Pro.app/Contents/Info' CFBundleShortVersionString 2>/dev/null || true");
  r.schermo=SA.doShellScript("system_profiler SPDisplaysDataType | grep -i -E 'resolution|retina|ui looks' || true");
  try { r.finestre=LP.windows().map(function(w){return {t:w.name(),p:w.position(),s:w.size()};}); } catch(e){ r.finestre='ERR '+e; }
  r.dir=DIR; return r; }
function shot(name){ LP.frontmost=true; delay(0.6); var p=SHOT+'/'+name+'.png', t='/tmp/sonora_shot_'+Date.now()+'.png'; SA.doShellScript('/usr/sbin/screencapture -x -t png '+q(t)); mkdirs(SHOT); putFile(t,p); return 'png '+name; }
function sh(cmd){ return SA.doShellScript(cmd); }

// --- helper audit 13 (Claude) ---
function mi(path){ // path: ['File','Nuovo…'] ; voci con prefisso
  var m=LP.menuBars[0].menuBarItems.byName(path[0]); var cur=m.menus[0];
  for (var i=1;i<path.length;i++){ var it=cur.menuItems().filter(function(x){ var t=''; try{t=x.title();}catch(e){} return t===path[i]||t.indexOf(path[i])===0; })[0];
    if(!it) return null; if (i===path.length-1) return it; cur=it.menus[0]; }
  return null; }
function clickMenu(path){ LP.frontmost=true; delay(0.3); var it=mi(path); if(!it) return 'voce non trovata '+path.join(' > '); it.click(); delay(1); return 'ok '+path.join(' > '); }
function menuTitles(t){ var m=LP.menuBars[0].menuBarItems.byName(t).menus[0]; return m.menuItems().map(function(x){ var s; try{s=x.title();}catch(e){} return s; }); }
function key(k, mods){ LP.frontmost=true; delay(0.3); var u=[]; (mods||'').split('').forEach(function(c){ u.push({c:'command down',s:'shift down',o:'option down',x:'control down'}[c]); });
  if (typeof k==='number') se.keyCode(k,{using:u}); else se.keystroke(k,{using:u}); delay(0.8); return 'tasto '+k+' '+(mods||''); }
function wins(){ return LP.windows().map(function(w,i){ var o={i:i}; try{o.t=w.name();o.p=w.position();o.s=w.size();o.sub=A(w,'AXSubrole');}catch(e){} return o; }); }
function dumpSave(name, idx, maxd){ var d=dumpWindow(idx||0, maxd||40); save('finestre/'+name+'.json', d); return 'salvato finestre/'+name+' '+d.title+' '+d.pos+' '+d.size; }
function mbSave(name){ var r=menubar(); save('menu/menubar_IT_'+name+'.json', r); return r.map(function(m){ return m.title+':'+(m.items?m.items.length:'ERR'); }).join(', '); }
function cropWin(name, idx){ var w=LP.windows[idx||0]; var p=w.position(), s=w.size(); return crop(name,p[0],p[1],s[0],s[1]); }
function flat(e, maxd, d){ d=d||0; var out=[]; var ch=[]; try{ ch=e.uiElements(); }catch(x){}
  ch.forEach(function(c){ var p={}; try{p=c.properties();}catch(x){}
    out.push([d,p.role,p.subrole||'',p.title||'',p.description||'',(typeof p.value==='object'||p.value===undefined||p.value===null)?'':String(p.value).slice(0,40),p.position,p.size].join(' | '));
    if (d<maxd) out=out.concat(flat(c,maxd,d+1)); }); return out; }
function flatWin(idx, maxd, filt){ var r=flat(LP.windows[idx||0], maxd||6); if (filt) r=r.filter(function(s){ return s.indexOf(filt)>=0; }); return r.join('\n'); }
function press(e){ e.actions.byName('AXPress').perform(); delay(0.8); return 'premuto'; }
function findDesc(s, idx){ return findAll(LP.windows[idx||0], function(e){ var d=A(e,'AXDescription'), t=A(e,'AXTitle'); return (d&&d===s)||(t&&t===s); }); }
function pressDesc(s, idx, n){ var r=findDesc(s, idx); if(!r.length) return 'non trovato '+s; return press(r[n||0]); }
function escMenus(){ se.keyCode(53); delay(0.4); return 'esc'; }
'helper 13'
function openBtn(p){ var b=(typeof p==='string')?null:byPath(p); LP.frontmost=true; delay(0.2); try{ b.actions.byName('AXPress').perform(); }catch(e){ try{ b.actions.byName('AXShowMenu').perform(); }catch(e2){ return 'ERR '+e2; } } delay(1); return b; }
function grabMenu(p, file, png){ var b=openBtn(p); if (typeof b==='string') return b; var ms=[]; try{ ms=b.menus(); }catch(x){}
  var r; if (ms.length){ r=[{button:A(b,'AXDescription')||A(b,'AXTitle'), pos:A(b,'AXPosition'), size:A(b,'AXSize'), items:walkMenu(ms[0])}];
    var mp=ms[0].position(), msz=ms[0].size(); if(png) crop(png, mp[0]-4, mp[1]-4, msz[0]+8, msz[1]+8); r[0].menu_pos=mp; r[0].menu_size=msz; }
  else { var om=openMenus(); r=om.length?[{button:A(b,'AXDescription')||A(b,'AXTitle'), pos:A(b,'AXPosition'), size:A(b,'AXSize'), items:om[0], nota:'letto da openMenus'}]:null; }
  escMenus(); if(!r) return 'nessun menu'; save('menu/'+file+'.json', r); return file+': '+r[0].items.length+' voci'+(r[0].menu_pos?' menu@'+r[0].menu_pos+' '+r[0].menu_size:''); }
function mbtn(rootPath, desc, n){ var root=byPath(rootPath); var r=findAll(root,function(e){ var ro=e.role(); return (ro==='AXMenuButton'||ro==='AXPopUpButton') && (A(e,'AXDescription')===desc||A(e,'AXTitle')===desc); }); return r[n||0]; }
function grabMenuE(b, file, png){ LP.frontmost=true; delay(0.2); try{ b.actions.byName('AXPress').perform(); }catch(e){ try{ b.actions.byName('AXShowMenu').perform(); }catch(e2){ return 'ERR '+e2; } } delay(1);
  var ms=[]; try{ ms=b.menus(); }catch(x){} var r;
  if (ms.length){ r=[{button:A(b,'AXDescription')||A(b,'AXTitle'), pos:A(b,'AXPosition'), size:A(b,'AXSize'), items:walkMenu(ms[0])}];
    var mp=ms[0].position(), msz=ms[0].size(); r[0].menu_pos=mp; r[0].menu_size=msz; if(png) crop(png, mp[0]-4, mp[1]-4, msz[0]+8, msz[1]+8); }
  else { var om=openMenus(); r=om.length?[{button:A(b,'AXDescription')||A(b,'AXTitle'), pos:A(b,'AXPosition'), size:A(b,'AXSize'), items:om[0], nota:'letto da openMenus'}]:null; if(png && r) shot(png); }
  escMenus(); if(!r) return 'nessun menu'; save('menu/'+file+'.json', r); return file+': '+r[0].items.length+' voci'+(r[0].menu_pos?' menu@'+r[0].menu_pos+' '+r[0].menu_size:''); }
function BR(){ var w=LP.windows[0]; return w.uiElements().filter(function(e){ return A(e,'AXDescription')==='Browser' && e.role()==='AXGroup'; })[0]; }
function brSide(){ var b=BR(); return findAll(b,function(e){ return e.role()==='AXCheckBox' && e.position()[0]===8; }); }
function brEl(help){ return findAll(BR(),function(e){ return A(e,'AXHelp')===help; })[0]; }
function anyMenus(root){ root=root||LP.windows[0]; return findAll(root,function(e){ return e.role()==='AXMenu'; }); }
function grabSwift(btn, file, png, sub){ LP.frontmost=true; btn.actions.byName('AXPress').perform(); delay(1.2);
  var ms=anyMenus(btn); if(!ms.length) ms=anyMenus(); var r=null;
  if (ms.length){ var m=ms[0]; r=[{button:A(btn,'AXHelp')||A(btn,'AXDescription'), pos:btn.position(), size:btn.size(), menu_pos:m.position(), menu_size:m.size(), items:walkMenu(m)}];
    if(png) crop(png, m.position()[0]-4, m.position()[1]-4, m.size()[0]+8, m.size()[1]+8); save('menu/'+file+'.json', r); }
  escMenus(); return r? file+': '+r[0].items.length+' voci @'+r[0].menu_pos+' '+r[0].menu_size : 'nessun AXMenu'; }
function pickIn(btn, title){ LP.frontmost=true; btn.actions.byName('AXPress').perform(); delay(1); var ms=btn.menus(); if(!ms.length){ escMenus(); return 'nessun menu'; }
  var it=ms[0].menuItems().filter(function(x){ var t=''; try{t=x.title();}catch(e){} return t===title; })[0]; if(!it){ escMenus(); return 'voce non trovata '+title; } it.click(); delay(1.5); return 'scelto '+title; }
function props(e){ var p={}; try{ p=e.properties(); return p; }catch(x){}
  ['role','subrole','title','description','help','value','enabled','position','size'].forEach(function(k){ try{ p[k]=e[k](); }catch(y){} });
  if(p.description===undefined){ try{ p.description=A(e,'AXDescription'); }catch(y){} } p._fallback=true; return p; }
function node(e,d,maxd){
  var p=props(e);
  var o={role:p.role, sub:p.subrole||undefined, title:p.title||undefined, desc:p.description||undefined,
    help:p.help||undefined, value:(p.value===null||p.value===undefined||typeof p.value==='object')?undefined:p.value,
    enabled:p.enabled, pos:p.position, size:p.size};
  if (o.role==='AXSlider'||o.role==='AXValueIndicator'||o.role==='AXIncrementor'){ o.min=A(e,'AXMinValue'); o.max=A(e,'AXMaxValue'); }
  if (d<maxd){ var ch=[]; try{ ch=e.uiElements(); }catch(x){}
    if (ch.length){ o.ch=[]; for (var i=0;i<ch.length;i++){ try{ o.ch.push(node(ch[i],d+1,maxd)); }catch(z){ o.ch.push({err:''+z}); } } } }
  return o;
}
function flat(e, maxd, d){ d=d||0; var out=[]; var ch=[]; try{ ch=e.uiElements(); }catch(x){}
  ch.forEach(function(c){ try{ var p=props(c);
    out.push([d,p.role,p.subrole||'',p.title||'',p.description||'',(typeof p.value==='object'||p.value===undefined||p.value===null)?'':String(p.value).slice(0,40),p.position,p.size].join(' | '));
    if (d<maxd) out=out.concat(flat(c,maxd,d+1)); }catch(z){ out.push(d+' ERR '+z); } }); return out; }
function SH(){ var s=LP.windows[0].sheets(); return s.length?s[0]:null; }
function dlgVariant(idx, name, dettagli){ var sh=SH(); if(!sh) return 'nessun foglio'; var rb=findAll(sh,function(e){return e.role()==='AXRadioButton'}); rb[idx].actions.byName('AXPress').perform(); delay(0.8);
  sh=SH(); var tri=findAll(sh,function(e){return e.role()==='AXDisclosureTriangle'})[0]; if (tri && ((tri.value()?1:0)!==(dettagli?1:0))){ tri.actions.byName('AXPress').perform(); delay(1); }
  sh=SH(); var p=sh.position(), s=sh.size(); save('finestre/dialogo_crea_nuova_traccia_'+name+'_IT.json',{title:'Crea nuova traccia', pos:p, size:s, tree:node(sh,0,25)}); crop('dialogo_crea_nuova_traccia_'+name, p[0],p[1],s[0],s[1]); return name+' '+p+' '+s; }

// --- helper audit 13, sessione 12/12 ---
function MW(){ var ws=LP.windows(); for (var i=0;i<ws.length;i++){ try{ if (A(ws[i],'AXSubrole')==='AXStandardWindow' && / - /.test(ws[i].name()) && ws[i].size()[0]>2000) return ws[i]; }catch(e){} } return LP.windows[0]; }
function wf(){ var w=MW(); return {t:w.name(), p:w.position(), s:w.size(), full:A(w,'AXFullScreen')}; }
function dlgBtn(title){ var ws=LP.windows(); for (var i=0;i<ws.length;i++){ if (A(ws[i],'AXSubrole')==='AXStandardWindow' && ws[i].size()[0]>2000) continue; var b=findAll(ws[i],function(e){return e.role()==='AXButton' && A(e,'AXTitle')===title;}); if (b.length){ press(b[0]); return 'premuto '+title+' in '+i; } } return 'non trovato '+title; }
function tracks(){ var w=MW(); return findAll(w,function(e){ return e.role()==='AXLayoutItem' || (e.role()==='AXGroup' && /^Traccia/.test(A(e,'AXDescription')||'')); }).map(function(e){return [e.role(),A(e,'AXDescription'),A(e,'AXSelected'),e.position()];}); }
'h1212'
function TH(){ return byPath([8,1,0,1,0,0]); }
function trk(){ return TH().uiElements().filter(function(e){return e.role()==='AXLayoutItem';}).map(function(e){ return [A(e,'AXDescription'), e.uiElements()[0].value(), e.position()[1], e.size()[1]]; }); }
function tog(n, want){ var tb=byPath([0]); var c=findAll(tb,function(e){return A(e,'AXDescription')===n && e.role()==='AXCheckBox';})[0]; if(!c) return n+' ?'; if ((c.value()?1:0)!==want){ LP.frontmost=true; c.actions.byName('AXPress').perform(); delay(1); } return n+'='+c.value(); }
function walkOpen(t){ LP.frontmost=true; delay(0.3); var bi=LP.menuBars[0].menuBarItems.byName(t); bi.click(); delay(1.0); var o={title:t}; try{ o.items=walkMenu(bi.menus[0]); }catch(x){ o.err=''+x; } se.keyCode(53); delay(0.5); return o; }
function menubarOpen(){ var bi=LP.menuBars[0].menuBarItems(), r=[]; for (var i=1;i<bi.length;i++){ r.push(walkOpen(bi[i].title())); } return r; }
function mbSaveOpen(name){ var r=menubarOpen(); save('menu/menubar_IT_'+name+'.json', r); return r.map(function(m){ return m.title+':'+(m.items?m.items.length:'ERR'); }).join(', '); }
function BP(p){ var e=BR(); for (var i=0;i<p.length;i++){ e=e.uiElements()[p[i]]; } return e; }
function brSave(name, png){ var b=BR(); save('finestre/'+name+'_IT.json',{title:'Browser', finestra:wf(), pos:b.position(), size:b.size(), tree:node(b,0,30)}); if(png) crop(png, b.position()[0], b.position()[1], b.size()[0], b.size()[1]); return name; }
function localPick(p, titles){ var b=(p instanceof Array)?byPath(p):p; LP.frontmost=true; delay(0.2); try{ b.actions.byName('AXPress').perform(); }catch(e){ b.actions.byName('AXShowMenu').perform(); } delay(1); var ms=b.menus(); if(!ms.length){ ms=anyMenus(b); } if(!ms.length){ escMenus(); return 'nessun menu'; }
  var cur=ms[0]; for (var i=0;i<titles.length;i++){ var it=cur.menuItems().filter(function(x){ var t=''; try{t=x.title();}catch(e){} return t===titles[i]||t.indexOf(titles[i])===0; })[0]; if(!it){ escMenus(); escMenus(); return 'voce non trovata '+titles[i]; }
    if (i===titles.length-1){ it.click(); delay(1.2); return 'ok '+titles.join(' > '); } it.click(); delay(0.6); cur=it.menus[0]; } }
function findItem(menuJson, t){ }
function insBtns(){ return findAll(byPath([7,0,0]),function(e){return e.role()==='AXButton' && (A(e,'AXValue')==='Contratto'||A(e,'AXValue')==='Espansa') && e.position()[0]<100;}); }
function insSave(name, png){ var ins=byPath([7]); save('finestre/'+name+'_IT.json',{title:'Inspector', finestra:wf(), pos:ins.position(), size:ins.size(), tree:node(ins,0,30)}); if(png) crop(png,0,139,235,1301); return name; }
function SA_(){ var w=MW(); var ed=w.uiElements().filter(function(e){ return findAll(e,function(x){return A(x,'AXDescription')==='Step sequencer' && x.role()==='AXGroup';}).length>0 || A(e,'AXDescription')==='Step sequencer'; }); return ed; }
function steps(){ var w=MW(); var sc=findAll(w,function(e){ return e.role()==='AXScrollArea' && e.position()[1]>900 && findAll(e,function(x){return /di 16/.test(A(x,'AXDescription')||'');}).length>0; })[0]; return sc.uiElements().filter(function(e){ return e.role()==='AXButton'; }); }
function steps(){ var sc=byPath([9,2,0,0,0]); return sc.uiElements().filter(function(e){ return e.role()==='AXButton'; }); }
function cgClick(x,y,flags){ ObjC.import('CoreGraphics'); var p={x:x,y:y};
  var d=$.CGEventCreateMouseEvent(null, $.kCGEventLeftMouseDown, p, $.kCGMouseButtonLeft); if(flags) $.CGEventSetFlags(d, flags); $.CGEventPost($.kCGHIDEventTap, d); delay(0.08);
  var u=$.CGEventCreateMouseEvent(null, $.kCGEventLeftMouseUp, p, $.kCGMouseButtonLeft); if(flags) $.CGEventSetFlags(u, flags); $.CGEventPost($.kCGHIDEventTap, u); delay(0.3); return 'clic '+x+','+y; }
function shiftClick(x,y){ ObjC.import('CoreGraphics'); return cgClick(x,y,$.kCGEventFlagMaskShift); }
// --- schermo intero (AXFullScreen=true): la struttura AX cambia ---
function TB(){ var w=MW(); var g=w.uiElements(); for (var i=0;i<g.length;i++){ if (g[i].role()==='AXToolbar') return g[i]; var c=g[i].uiElements(); for (var j=0;j<c.length;j++) if (c[j].role()==='AXToolbar') return c[j]; } return null; }
function tog(n, want){ var tb=TB(); var c=findAll(tb,function(e){return A(e,'AXDescription')===n && e.role()==='AXCheckBox';})[0]; if(!c) return n+' ?'; if ((c.value()?1:0)!==want){ LP.frontmost=true; c.actions.byName('AXPress').perform(); delay(1); } return n+'='+c.value(); }
function topIdx(desc){ var g=MW().uiElements(); for (var i=0;i<g.length;i++){ var c=g[i]; if (A(c,'AXDescription')===desc) return i; var cc=c.uiElements(); for (var j=0;j<cc.length;j++) if (A(cc[j],'AXDescription')===desc) return i; } return -1; }
function TH(){ var g=MW().uiElements(); for (var i=0;i<g.length;i++){ var r=findAll(g[i],function(e){return A(e,'AXDescription')==='Intestazione di Tracce';}); if (r.length) return r[0]; } return null; }
function isFull(){ return A(MW(),'AXFullScreen'); }
function ensureFull(){ var w=MW(); if (!A(w,'AXFullScreen')){ w.attributes.byName('AXFullScreen').value=true; delay(4); return 'rimesso a schermo intero'; } return 'schermo intero ok'; }

// --- Cornice fissa della finestra principale, scelta dall'utente il 12/12 ---
var FRAME = {p:[0,31], s:[2560,1396]};
function fixFrame(){ var w=MW(); var r={prima:[w.position(),w.size(),A(w,'AXFullScreen')]};
  try { if (A(w,'AXFullScreen')) { w.attributes.byName('AXFullScreen').value=false; delay(4); w=MW(); } } catch(e){}
  var p=w.position(), s=w.size();
  if (p[0]!==FRAME.p[0]||p[1]!==FRAME.p[1]||s[0]!==FRAME.s[0]||s[1]!==FRAME.s[1]){ w.position=FRAME.p; w.size=FRAME.s; delay(2); r.corretta=true; }
  r.dopo=[w.position(),w.size()]; return r; }
// --- 12/12 pomeriggio: sposta il puntatore fuori dagli elementi (evita tooltip nei PNG)
function mouseAway(x,y){ ObjC.import('CoreGraphics'); var e=$.CGEventCreateMouseEvent(null, $.kCGEventMouseMoved, {x:x||2000,y:y||1300}, $.kCGMouseButtonLeft); $.CGEventPost($.kCGHIDEventTap, e); delay(1.2); return 'mouse via'; }
// --- menu contestuale via AXShowMenu (12/12 pomeriggio)
function ctxGrab(e, file, png){ LP.frontmost=true; delay(0.2); e.actions.byName('AXShowMenu').perform(); delay(1.2); var ms=[]; try{ ms=e.menus(); }catch(x){} var r;
  if (ms.length){ var mp=ms[0].position(), msz=ms[0].size(); r=[{elemento:A(e,'AXDescription'), pos:e.position(), size:e.size(), items:walkMenu(ms[0]), menu_pos:mp, menu_size:msz}]; if(png) crop(png, mp[0]-4, mp[1]-4, msz[0]+8, msz[1]+8); }
  else { var om=openMenus(); if(om.length){ r=[{elemento:A(e,'AXDescription'), items:om[0], nota:'letto da openMenus'}]; if(png) shot(png); } }
  escMenus(); if(!r) return 'nessun menu'; save('menu/'+file+'.json', r); return file+': '+r[0].items.length+' voci'+(r[0].menu_pos?' menu@'+r[0].menu_pos+' '+r[0].menu_size:''); }
function cell(s,t){ return byPath([8,1,0,1,1,0,(t-1)*8+(s-1)]); }
function rightClick(x,y){ ObjC.import('CoreGraphics'); var p={x:x,y:y};
  var d=$.CGEventCreateMouseEvent(null, $.kCGEventRightMouseDown, p, $.kCGMouseButtonRight); $.CGEventPost($.kCGHIDEventTap, d); delay(0.08);
  var u=$.CGEventCreateMouseEvent(null, $.kCGEventRightMouseUp, p, $.kCGMouseButtonRight); $.CGEventPost($.kCGHIDEventTap, u); delay(1.0); return 'destro '+x+','+y; }
function ctxAt(x,y,file,png){ LP.frontmost=true; delay(0.2); rightClick(x,y); var om=[]; var els=LP.uiElements(); var m=null; for (var i=0;i<els.length;i++){ try{ if (els[i].role()==='AXMenu'){ m=els[i]; break; } }catch(x){} }
  if(!m){ var w=MW(); var c=findAll(w.uiElements()[8]||w,function(e){return e.role()==='AXMenu';}); m=c[0]; }
  if(!m){ escMenus(); return 'nessun menu'; } var mp=m.position(), msz=m.size(); if(png) crop(png, mp[0]-4, mp[1]-4, msz[0]+8, msz[1]+8);
  var r=[{clic:[x,y], items:walkMenu(m), menu_pos:mp, menu_size:msz}]; escMenus(); save('menu/'+file+'.json', r); return file+': '+r[0].items.length+' voci menu@'+mp+' '+msz; }
function insertFx(name, slotPath){ var b=byPath(slotPath||[7,0,2,0,0,13]); LP.frontmost=true; delay(0.3); b.actions.byName('AXPress').perform(); delay(1.2); se.keystroke(name); delay(1.5); se.keyCode(125); delay(0.4); se.keyCode(36); delay(3); return JSON.stringify(wins()); }
var PP = DIR.replace(/\/ax$/,'')+'/plugin_params';
function plugView(v){ var w=LP.windows[0]; var b=findAll(w,function(e){return e.role()==='AXMenuButton' && A(e,'AXDescription')==='vista';})[0]; if(!b) return 'nessun menu vista'; return localPick(b,[v]); }
function plugCtl(tag){ LP.frontmost=true; var r=[plugView('Controlli')]; delay(1.5); var w=LP.windows[0]; r.push(JSON.stringify([w.position(),w.size()])); mouseAway(); cropWin('plugin_'+tag+'_controlli_default',0); save('finestre/plugin_'+tag+'_controlli_default_IT.json', dumpWindow(0,40));
  var p=strip(pluginDump()); write(PP+'/'+tag+'_default.json', JSON.stringify({plugin:tag, versione:'Logic Pro 13.0', finestra:[w.position(),w.size()], parametri:p},null,1)); r.push(p.length+' parametri'); return r.join(' '); }
function spot(name, vals){ LP.frontmost=true; var s=findAll(LP.windows[0],function(e){return e.role()==='AXSlider' && (A(e,'AXDescription')===name);})[0];
  if(!s){ var p=pluginDump().filter(function(x){return x.nome===name && x.tipo==='cursore';})[0]; s=p?p._e:null; } if(!s) return 'non trovato '+name;
  var d=s.value(), r=[]; vals.forEach(function(v){ moveTo(s,v); delay(0.15); r.push([s.value(), A(s,'AXValueDescription')]); }); moveTo(s,d); delay(0.15); r.push(['ripristino', s.value(), A(s,'AXValueDescription')]); return r; }
function popOpts(name){ var p=pluginDump().filter(function(x){return x.nome===name && x.tipo==='menu';})[0]; if(!p) return 'non trovato'; var b=p._e; LP.frontmost=true; b.actions.byName('AXPress').perform(); delay(1); var ms=b.menus(); var r=ms.length? ms[0].menuItems().map(function(m){ return [m.title(), A(m,'AXMenuItemMarkChar')]; }):'nessun menu'; escMenus(); return r; }
function emptySlot(){ var st=byPath([7,0,2,0,0]); var ch=st.uiElements(); for (var i=0;i<ch.length;i++){ if (A(ch[i],'AXDescription')==='plugin audio') return [7,0,2,0,0,i]; } return null; }
function plugEd(tag){ mouseAway(); var w=LP.windows[0]; cropWin('plugin_'+tag+'_editor_default',0); save('finestre/plugin_'+tag+'_editor_default_IT.json', dumpWindow(0,40)); return tag+' editor '+JSON.stringify([w.position(),w.size()]); }
// 13/12: byPath sempre sulla finestra principale (una finestra plug-in davanti spostava gli indici)
function byPath(p){ var e=MW(); for (var i=0;i<p.length;i++){ e=e.uiElements()[p[i]]; } return e; }
function PW(){ var ws=LP.windows(); for (var i=0;i<ws.length;i++){ try{ if (A(ws[i],'AXSubrole')==='AXDialog' && findAll(ws[i],function(e){return A(e,'AXDescription')==='vista';}).length) return ws[i]; }catch(e){} } return null; }
function closePW(){ var w=PW(); if(!w) return 'nessuna finestra plug-in'; var b=findAll(w,function(e){return e.role()==='AXButton' && A(e,'AXDescription')==='chiudi';})[0]; b.actions.byName('AXPress').perform(); delay(1); return 'chiusa'; }
function emptySlotIn(k){ var st=byPath([7,0,2,0,k]); var ch=st.uiElements(); for (var i=0;i<ch.length;i++){ if (A(ch[i],'AXDescription')==='plugin audio') return [7,0,2,0,k,i]; } return null; }
function kcPick(title){ var b=LP.windows[0].uiElements()[3]; LP.frontmost=true; b.actions.byName('AXPress').perform(); delay(1.2); var ms=b.menus(); if(!ms.length){ escMenus(); return 'nessun menu'; } var it=ms[0].menuItems().filter(function(m){ var t=''; try{t=m.title();}catch(e){} return t===title; })[0]; if(!it){ escMenus(); return 'voce non trovata'; } it.click(); delay(2); return 'ok '+title; }
