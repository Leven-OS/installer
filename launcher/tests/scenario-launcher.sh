# The launcher over invented disks and a pretended place of publishing. Run with tools/test-linux/shell.sh from Leven-OS/leven,
# LAUNCHER=<build folder made with release.sh>; nothing here touches a disk
kill $shell; wait $shell 2>/dev/null
T=$(mktemp -d); L=$HOME/record/$NAME-settings.log; REAL=$LAUNCHER/leven-launcher-helper; TESTS=$(dirname "$SCENARIO")
export XDG_DATA_DIRS=$LAUNCHER/share:$XDG_DATA_DIRS LEVEN_LAUNCHER_HELPER=$T/helper; mkdir -p "$T/home" "$T/web"
printf 'XDG_DOWNLOAD_DIR="%s"\n' "$T/home" >>"$XDG_CONFIG_HOME/user-dirs.dirs"
# Flash drives are always invented, the real helper never gets to writing
cat >"$T/helper" <<H
#!/bin/sh
case \$1 in
check) exec cat $T/drives;;
sticks) exec cat $T/sticks;;
write) cat >$T/job; [ -s $T/fault ] && { sleep 0.5; exec cat $T/fault; }
    for n in 1 2 3 4 5 6 7 8 9; do echo "{\"step\":\"write\",\"done\":\${n}000000}"; sleep 0.25; done
    echo '{"step":"verify","done":15000000}'; sleep 1; echo '{"step":"written"}';;
release) exec $REAL release;;
esac
H
chmod +x "$T/helper"; echo '{"sticks":[]}' >"$T/sticks"
W='{"id":"0","fingerprint":"a","label":"Samsung SSD 980","extent":1000204886016,"is_vacant":SPACE,"windows":true,"bitlocker":true,"linux":false,"blank":false,"entire":"","vacant":"WHY"}'
windows() { echo "{\"uefi\":true,\"system\":\"Windows\",\"restart\":\"unproven\",\"drives\":[$(echo "$W" | sed "s/SPACE/$1/; s/WHY/$2/")]}" >"$T/drives"; }
linux='{"uefi":true,"system":"Ubuntu","restart":"unproven","drives":[{"id":"/dev/sda","fingerprint":"a","label":"WDC WD10EZEX","extent":1000204886016,"is_vacant":0,"windows":false,"bitlocker":false,"linux":true,"blank":false,"entire":"","vacant":"differs-linux"}]}'
ROW=100 YES=230
S=${SHOT:-launcher}
# Where the content of the window is, and the panel inside it
measure() {
    read -r X Y W_ H < <(detect '(g=>[g.x,g.y,g.width,g.height].map(Math.round).join(" "))(workspace.activeWindow.clientGeometry)')
    E=$((H < 560 ? 12 : 24)); PW=$((W_ - 2 * E < 760 ? W_ - 2 * E : 760)); R=$((H - 2 * (36 + 2 * E))); PH=$((R < 680 ? R : 680))
}
click() { input click $((X + $1)) $((Y + $2)); }
further() { click $(((W_ + PW) / 2 - 100)) $(((H + PH) / 2 - 34)); sleep 0.8; }
row() { click $((W_ / 2)) $(((H - PH) / 2 + E + $1)); sleep 0.5; }
start() { "$LAUNCHER/leven-launcher" --language "${1:-cs_CZ}" >>"$L" 2>&1 & p=$!; sleep 2.5; measure; }
stop() { kill $p; wait $p 2>/dev/null; sleep 0.3; }
cp "$RELEASE"/* "$T/web/"; I=$(sed 's/.*"file":"//; s/".*//' "$T/web/offer.json")
# F is the image or its first piece, CUT breaks the connection in the middle of a download
F=$I; CUT=16000000; if [ ! -e "$T/web/$I" ]; then F=$I.001; CUT=$(($(stat -c %s "$T/web/$F") / 2)); fi
python3 "$TESTS/server.py" "$T/web" "${PORT:-8123}" >"$T/web.log" 2>&1 & web=$!; sleep 0.5

windows 214748364800 ""; start; screenshot $S-welcome
echo "window $X $Y $W_ $H"; over "the first screen is an ordinary window" equals "$(detect 'String(workspace.activeWindow.fullScreen)')" false
input key_cap enter; sleep 0.8; screenshot $S-destination
further; over "nothing goes on without a choice" [ ! -s "$T/web.log" ]
row 150; screenshot $S-beside; further; screenshot $S-summary
further; sleep 0.4; over "without the BitLocker key nothing is downloaded" [ ! -s "$T/web.log" ]
click $((W_ / 2 + PW / 2 - 82)) $(((H - PH) / 2 + E + 178)); sleep 0.5; screenshot $S-summary-ready
echo $CUT >"$T/web/cut"; touch "$T/web/slow"; further; screenshot $S-download; sleep 3.5; screenshot $S-interrupted
over "a lost connection keeps what is downloaded" [ -s "$T/home/$I.part" ]
rm -f "$T/web/slow"; input key_cap tab; input key_cap tab; input key_cap enter; sleep 2; screenshot $S-done
over "it went on from the same place" grep -qE "$F bytes=[1-9]" "$T/web.log"
over "the file is whole and nothing else is left" equals "$(ls "$T/home") $(sha256sum <"$T/home/$I")" "$I $(cat "$T/web/$I"* | sha256sum)"
echo '{"sticks":[{"id":"/dev/sdy","fingerprint":"p","label":"Kingston DataTraveler 3.0","extent":15518924800,"names":["FOTKY"]},{"id":"/dev/sdz","fingerprint":"q","label":"SanDisk Ultra","extent":30752636928,"names":[]}]}' >"$T/sticks"
sleep 2.5; further; over "nothing is erased without choosing a flash drive" [ ! -e "$T/job" ]
row "$ROW"; further; screenshot $S-stick; over "and without the separate yes" [ ! -e "$T/job" ]
click $((W_ / 2 + PW / 2 - 82)) $(((H - PH) / 2 + E + YES)); sleep 0.5; screenshot $S-stick-ready
echo '{"error":"stick-inUse"}' >"$T/fault"; further; sleep 0.6; screenshot $S-stick-fault; input key_cap tab; input key_cap enter; sleep 0.8; rm "$T/fault"
row "$ROW"; click $((W_ / 2 + PW / 2 - 82)) $(((H - PH) / 2 + E + YES)); sleep 0.5; further; sleep 0.6; screenshot $S-writing
over "the chosen flash drive and the checked file go to the helper" equals "$(python3 -c 'import json,sys; j=json.load(open(sys.argv[1])); print(j["id"], j["fingerprint"], j["image"], j["size"], len(j["sha256"]))' "$T/job")" "/dev/sdy p $T/home/$I $(cat "$T/web/$I"* | wc -c) 64"
sleep 1.8; screenshot $S-verifying; sleep 1; screenshot $S-ready
stop
rows=$(wc -l <"$T/web.log"); start; input key_cap tab; input key_cap enter; sleep 2; screenshot $S-again
over "the same file is not downloaded twice" bash -c "! tail -n +$((rows + 1)) $T/web.log | grep -q '\.iso'"
stop; echo mine >"$T/home/$I"; start; input key_cap tab; input key_cap enter; sleep 1.2; screenshot $S-exists
over "a different file of the same name stays" equals "$(cat "$T/home/$I")" mine
stop; rm "$T/home/$I"
printf x | dd of="$T/web/$F" bs=1 seek=100 conv=notrunc status=none; start; input key_cap tab; input key_cap enter; sleep 2; screenshot $S-changed
over "a changed file is removed" equals "$(ls "$T/home")" ""
stop; cp "$RELEASE/$I"* "$T/web/"; sed -i 's/"version":"/&9/' "$T/web/offer.json"; start; input key_cap tab; input key_cap enter; sleep 1.5
over "a changed offer is refused before downloading" bash -c "[ -z '$(ls "$T/home")' ] && ! tail -1 $T/web.log | grep -q '\.iso'"
stop; cp "$RELEASE/offer.json" "$T/web/"; touch "$T/web/slow"; start; input key_cap tab; input key_cap enter; sleep 1; input key_cap esc; sleep 0.8; screenshot $S-cancelled
over "cancelling leaves nothing behind" equals "$(ls "$T/home")" ""
input key_cap tab; input key_cap enter; sleep 1; closeHere -x leven-launcher; sleep 0.8; rm -f "$T/web/slow" "$T/home"/*
windows 0 low-spots; start; input key_cap enter; sleep 0.8; screenshot $S-low; stop
echo "$linux" >"$T/drives"; start; input key_cap enter; sleep 0.8; screenshot $S-linux; stop
rm "$T/drives"; start; input key_cap enter; sleep 0.8; screenshot $S-unreadable; stop; echo "$linux" >"$T/drives"
start en_US; screenshot $S-english
click $((W_ - E - 45)) $((E + 18)); sleep 0.8; input key_cap down; input key_cap enter; sleep 3.5; measure; screenshot $S-switched
over "after switching the language it runs once more under the first process" equals "$(here -x leven-launcher | wc -l)" 2
click $((W_ - E - 45)) $((H - E - 18)); sleep 1; over "closing it ends both" bash -c "! kill -0 $p"
over "no errors in log" bash -c "! grep -qE 'TypeError|ReferenceError|Unable to assign|Binding loop|is not a type|did not load' $L"
kill $web; rm -rf "$T"
again
