#!/usr/bin/env bash
set -euo pipefail

if [[ $# -eq 0 ]]; then
    printf 'Usage : %s COMMANDE [ARGUMENTS...]\n' "$0" >&2
    printf 'Exemple : %s ./target/release/iwd-clicker-counter\n' "$0" >&2
    exit 2
fi

"$@" &
pid=$!
if ! kill -0 "$pid" 2>/dev/null; then
    printf 'Le processus n’a pas pu démarrer.\n' >&2
    exit 1
fi

clk_tck="$(getconf CLK_TCK)"
prev_ticks="$(awk '{print $14+$15}' "/proc/$pid/stat")"
prev_ns="$(date +%s%N)"
max_rss=0
sum_rss=0
max_cpu=0
sum_cpu=0
samples=0

cleanup() {
    kill -TERM "$pid" 2>/dev/null || true
}
trap cleanup INT TERM

printf '# os=%s session=%s\n' "$(uname -srmo)" "${XDG_SESSION_TYPE:-inconnue}"
printf '# pid=%s command=%s\n' "$pid" "$*"
printf '# cpu_percent: 100 = un coeur, non normalise par le nombre de coeurs\n'
printf 'timestamp,rss_kib,cpu_percent\n'
while kill -0 "$pid" 2>/dev/null; do
    sleep 1
    [[ -r "/proc/$pid/stat" ]] || break
    state="$(awk '{print $3}' "/proc/$pid/stat")"
    [[ "$state" == "Z" ]] && break

    ticks="$(awk '{print $14+$15}' "/proc/$pid/stat")"
    rss="$(awk '/^VmRSS:/ {print $2}' "/proc/$pid/status")"
    now_ns="$(date +%s%N)"
    [[ -n "$rss" ]] || rss=0
    delta_ticks=$((ticks - prev_ticks))
    elapsed_ns=$((now_ns - prev_ns))
    cpu="$(awk -v dt="$delta_ticks" -v ns="$elapsed_ns" -v hz="$clk_tck" 'BEGIN {
        if (ns <= 0) { print 0 } else { printf "%.6f", (dt / hz) / (ns / 1000000000) * 100 }
    }')"
    printf '%s,%s,%s\n' "$(date --iso-8601=seconds)" "$rss" "$cpu"

    if (( rss > max_rss )); then max_rss=$rss; fi
    sum_rss=$((sum_rss + rss))
    max_cpu="$(awk -v max="$max_cpu" -v cpu="$cpu" 'BEGIN {printf "%.6f", (cpu > max) ? cpu : max}')"
    sum_cpu="$(awk -v sum="$sum_cpu" -v cpu="$cpu" 'BEGIN {printf "%.6f", sum + cpu}')"
    samples=$((samples + 1))
    prev_ticks=$ticks
    prev_ns=$now_ns
done

wait "$pid" 2>/dev/null || true
trap - INT TERM
avg_cpu="$(awk -v sum="$sum_cpu" -v n="$samples" 'BEGIN {if (n > 0) {printf "%.6f", sum / n} else {print "NA"}}')"
avg_rss="$(awk -v sum="$sum_rss" -v n="$samples" 'BEGIN {if (n > 0) {printf "%.3f", sum / n} else {print "NA"}}')"
printf '# echantillons=%s rss_max_kib=%s rss_moyen_kib=%s cpu_moyen_pourcent=%s cpu_max_pourcent=%s\n' \
    "$samples" "$max_rss" "$avg_rss" "$avg_cpu" "$max_cpu"
printf '# Mesure processus et threads uniquement : ni FPS, ni frame times, ni latence en jeu.\n'
