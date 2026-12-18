#!/bin/bash
cd "$(dirname "$0")"; ID=$(cat last_send.txt); M0=$(cat last_out_md5.txt 2>/dev/null)
for i in $(seq 1 ${2:-330}); do head -1 out.txt 2>/dev/null | grep -q "#$ID" && { tail -n +2 out.txt | head -c ${1:-4000}; echo; exit 0; }
 if head -c 7 out.txt | grep -q ERRORE && [ "$(md5sum out.txt | cut -c1-32)" != "$M0" ]; then head -c 1500 out.txt; echo; exit 0; fi; sleep 0.5; done; echo TIMEOUT
