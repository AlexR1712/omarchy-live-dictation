#!/usr/bin/env bash
# Exercise the actual installer with tiny fixtures and no network.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export PATH="$tmp:$PATH" XDG_DATA_HOME="$tmp/data dir"
unset LIVE_DICTATION_MODELS
mkdir "$tmp/scripts"
cat > "$tmp/curl" <<'EOF'
#!/usr/bin/env bash
set -eu
echo "${!#}" >> "$XDG_DATA_HOME/downloads"
if [[ ${!#} == */tinylid.bin.gz && -e "$XDG_DATA_HOME/broken" ]]; then
    printf 'wrong file' > model.gz
else
    printf 'test' | gzip -n > model.gz
fi
EOF
chmod +x "$tmp/curl"
raw=$(printf 'test' | sha256sum | cut -d' ' -f1)
compressed=$(printf 'test' | gzip -n | sha256sum | cut -d' ' -f1)
sed -E "s/[a-f0-9]{64}/$raw/" models.sha256 > "$tmp/models.sha256"
sed -E "s/[a-f0-9]{64}/$compressed/" scripts/models > "$tmp/scripts/models"
chmod +x "$tmp/scripts/models"
cd "$tmp"
models="$XDG_DATA_HOME/live-dictation/models"
expect_failure() {
    if scripts/models "$@" &>/dev/null; then echo "Unexpected success: $*" >&2; exit 1; fi
}
expect_failure --unknown
expect_failure --check
[[ ! -e "$XDG_DATA_HOME" ]]
scripts/models
scripts/models --check
scripts/models
[[ $(wc -l < "$XDG_DATA_HOME/downloads") == 3 ]]
[[ $(stat -c %a "$models/lid.bin") == 600 ]]
echo old > "$models/asr.bin"
expect_failure --check
[[ $(wc -l < "$XDG_DATA_HOME/downloads") == 3 ]]
touch "$XDG_DATA_HOME/broken"
expect_failure
[[ $(cat "$models/asr.bin") == old ]]
[[ -z $(find "$models" -name '.setup.*') ]]
rm "$XDG_DATA_HOME/broken"
scripts/models
scripts/models --check
export LIVE_DICTATION_MODELS="$tmp/override"
expect_failure --check
scripts/models
[[ $(cat "$LIVE_DICTATION_MODELS/lid.bin") == test ]]
echo "Model setup tests passed."
