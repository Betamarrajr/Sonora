#!/bin/bash
cd "$(dirname "$0")"; ID=$RANDOM$RANDOM
printf '%s' "eval(read(DIR+'/lib.js'));'#$ID\n'+(function(){var r=($1);return typeof r==='string'?r:JSON.stringify(r,null,1)})()" > cmd.js
for i in $(seq 1 ${3:-300}); do head -1 out.txt 2>/dev/null | grep -q "#$ID" && { tail -n +2 out.txt | head -c ${2:-4000}; echo; exit 0; }; sleep 0.5; done; echo TIMEOUT
