// Sonora audit 13 — ascoltatore di accessibilità per Logic Pro (versione per WSM).
// Avvio:  osascript -l JavaScript <cartella>/ax/watcher.js <cartella>/ax
// Stop:   Ctrl+C nel Terminale.
// La cartella di Windows è montata in WebDAV e macOS ne tiene una copia in cache:
// per vedere subito i comandi di Claude legge e scrive i file direttamente via HTTP (curl).
ObjC.import('Foundation');
var DIR = null, ROOT = null, BASE = null;
var SA0 = Application.currentApplication(); SA0.includeStandardAdditions = true;
function qq(p){ return "'"+String(p).replace(/'/g,"'\\''")+"'"; }
function url(p){ if (ROOT && p.indexOf(ROOT)===0) return BASE + p.slice(ROOT.length).split('/').map(encodeURIComponent).join('/'); return null; }
function read(p){ var u=url(p);
  if (u){ try { return SA0.doShellScript('curl -sf --max-time 20 '+qq(u)); } catch(e){ return null; } }
  var s=$.NSString.stringWithContentsOfFileEncodingError(p,$.NSUTF8StringEncoding,null); return (s && !s.isNil()) ? s.js : null; }
function write(p,t){ var u=url(p);
  if (u){ var tmp='/tmp/sonora_put_'+Date.now()+'.txt'; $(String(t)).writeToFileAtomicallyEncodingError(tmp,true,$.NSUTF8StringEncoding,null);
    try { SA0.doShellScript('curl -sf --max-time 60 -T '+qq(tmp)+' '+qq(u)+'; rm -f '+qq(tmp)); return; } catch(e){} }
  $(String(t)).writeToFileAtomicallyEncodingError(p,true,$.NSUTF8StringEncoding,null); }
function del(p){ var u=url(p); if (u){ try { SA0.doShellScript('curl -sf --max-time 20 -X DELETE '+qq(u)); return; } catch(e){} }
  $.NSFileManager.defaultManager.removeItemAtPathError(p,null); }
var se = Application('System Events');
function run(argv){
  DIR = argv && argv.length ? argv[0] : $.NSString.stringWithString('~/Windows/D/Download/Sonora/audit13/ax').stringByExpandingTildeInPath.js;
  var m = SA0.doShellScript("mount | grep -i webdav | head -1");
  var mm = m.match(/^(\S+) on (.+?) \(webdav/);
  if (mm){ BASE = mm[1].replace(/\/$/,''); ROOT = mm[2]; }
  console.log('WebDAV: '+BASE+' -> '+ROOT);
  write(DIR+'/watcher_status.txt','attivo (curl) dal '+new Date());
  console.log('Ascoltatore attivo. Lascia aperta questa finestra; Ctrl+C per fermare.');
  while(true){
    var c = read(DIR+'/cmd.js');
    if (c !== null && c.length){
      del(DIR+'/cmd.js');
      var out;
      try { out = eval(c); if (typeof out !== 'string') out = JSON.stringify(out,null,1); }
      catch(e){ out = 'ERRORE: '+e; }
      write(DIR+'/out.txt', out);
      write(DIR+'/watcher_status.txt','ultimo comando '+new Date());
    }
    delay(0.5);
  }
}
