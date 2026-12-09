#!/bin/bash
# Zet Dartscheme op GitHub (openbaar), kopieert de Agenda-sleutel naar de secrets en start de build.
set -eu
cd "$(dirname "$0")"
REPO=timmmmmmmmn/Dartscheme
P="$HOME/AndroidStudioProjects/agenda-release.properties"
K="$HOME/AndroidStudioProjects/agenda-release.jks"

command -v gh >/dev/null || brew install gh
gh auth status >/dev/null 2>&1 || gh auth login

echo "→ Sleutel zoeken"
if [ ! -f "$P" ] || [ ! -f "$K" ]; then
  echo "Niet gevonden: $P of $K"
  echo "Bestanden in ~/AndroidStudioProjects:"; ls -1 "$HOME/AndroidStudioProjects"
  exit 1
fi
get() { { grep -iE "^[[:space:]]*($1)[[:space:]]*[=:]" "$P" || true; } | head -1 | sed -E 's/^[^=:]*[=:]//' | tr -d '\r' | sed 's/^[[:space:]]*//;s/[[:space:]]*$//;s/^"//;s/"$//'; }
SP=$(get 'AGENDA_KEYSTORE_PASSWORD|storePassword|keystorePassword|store\.password|KEYSTORE_PASSWORD')
KA=$(get 'AGENDA_KEY_ALIAS|keyAlias|key\.alias|KEY_ALIAS|alias')
KP=$(get 'AGENDA_KEY_PASSWORD|keyPassword|key\.password|KEY_PASSWORD')
[ -z "$KP" ] && KP="$SP"
if [ -z "$SP" ] || [ -z "$KA" ]; then
  echo "Kon wachtwoord/alias niet vinden. Namen in $P:"
  sed -E 's/[=:].*//' "$P"
  exit 1
fi
echo "→ Repo aanmaken"

if [ ! -d .git ]; then
  git init -q -b main
  git add -A
  git commit -qm "Dartscheme"
fi
gh repo view "$REPO" >/dev/null 2>&1 || gh repo create "$REPO" --public --source=. --remote=origin --description "WK darts-app voor Android, geschreven in Rust"

echo "→ Secrets zetten"
base64 -i "$K" | gh secret set AGENDA_KEYSTORE_BASE64 -R "$REPO"
printf %s "$SP" | gh secret set AGENDA_KEYSTORE_PASSWORD -R "$REPO"
printf %s "$KA" | gh secret set AGENDA_KEY_ALIAS -R "$REPO"
printf %s "$KP" | gh secret set AGENDA_KEY_PASSWORD -R "$REPO"

echo "→ Pushen"
git push -u origin main
echo
echo "Klaar. De build loopt nu: https://github.com/$REPO/actions"
echo "Over ±10 minuten staat de APK hier: https://github.com/$REPO/releases/latest"
