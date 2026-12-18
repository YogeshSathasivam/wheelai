#!/usr/bin/env bash
# Creates the self-signed certificate that signs WheelAI releases and stores it as the
# MACOS_SIGNING_CERT and MACOS_SIGNING_PASSWORD secrets of the GitHub repository.
#
# Why: macOS ties Accessibility permission and update checks to the app's signature. With one
# certificate for every release, permission survives updates and the updater accepts only builds
# signed by it. Run this once, keep the backup it writes somewhere safe (a password manager),
# and never commit it. Losing it means users reinstall WheelAI by hand once.
#
#   scripts/make-signing-identity.sh [backup-folder]
# Needs: gh, signed in with access to the repository (gh auth login).
set -euo pipefail
cd "$(dirname "$0")/.."

repo=${WHEELAI_REPO:-YogeshSathasivam/wheelai}
backup=${1:-$HOME/WheelAI-signing-backup}
name="WheelAI Release Signing"
[[ -e "$backup" ]] && { echo "$backup already exists; pass another folder." >&2; exit 1; }
gh auth status >/dev/null 2>&1 || { echo "Sign in first: gh auth login" >&2; exit 1; }

mkdir -m 700 "$backup"
cat > "$backup/openssl.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $name
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CNF
/usr/bin/openssl req -x509 -newkey rsa:3072 -sha256 -days 7300 -nodes \
  -config "$backup/openssl.cnf" -keyout "$backup/key.pem" -out "$backup/cert.pem" 2>/dev/null
password=$(/usr/bin/openssl rand -base64 24)
/usr/bin/openssl pkcs12 -export -inkey "$backup/key.pem" -in "$backup/cert.pem" \
  -name "$name" -passout "pass:$password" -out "$backup/WheelAI-signing.p12"
printf '%s\n' "$password" > "$backup/password.txt"
rm "$backup/key.pem" "$backup/openssl.cnf"
chmod 600 "$backup"/*

base64 -i "$backup/WheelAI-signing.p12" | gh secret set MACOS_SIGNING_CERT --repo "$repo"
gh secret set MACOS_SIGNING_PASSWORD --repo "$repo" < "$backup/password.txt"
echo "Saved MACOS_SIGNING_CERT and MACOS_SIGNING_PASSWORD to $repo."
echo "Backup in $backup. Move it to a password manager, then delete the folder."
