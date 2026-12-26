#!/usr/bin/env bash
# Executar localmente. Nenhuma senha vai para argumentos ou arquivos temporários.
set -euo pipefail
set +x
repo=marcelosanto/retronox
for ferramenta in gh keytool base64; do
    command -v "$ferramenta" >/dev/null || { echo "Instale $ferramenta antes de continuar." >&2; exit 1; }
done
gh auth status --hostname github.com
gh secret list --repo "$repo" --app actions
arquivo=${1:?Informe o caminho do keystore de upload}
test -s "$arquivo" || { echo "Keystore ausente ou vazio" >&2; exit 1; }
read -rp "Alias da chave de upload: " alias_upload
read -rsp "Senha do keystore: " loja
echo
read -rsp "Senha da chave (Enter se for a mesma): " chave
echo
chave=${chave:-$loja}
LOJA="$loja" CHAVE="$chave" keytool -certreq -keystore "$arquivo" -alias "$alias_upload" \
    -storepass:env LOJA -keypass:env CHAVE >/dev/null
LOJA="$loja" keytool -list -v -keystore "$arquivo" -alias "$alias_upload" -storepass:env LOJA
read -rp "Confira o certificado de upload na Play Console. Gravar ou substituir os quatro segredos em $repo? [sim/N] " resposta
[[ "$resposta" == sim ]] || exit 1
printf %s "$alias_upload" | gh secret set ANDROID_KEY_ALIAS --repo "$repo"
printf %s "$loja" | gh secret set ANDROID_KEYSTORE_PASSWORD --repo "$repo"
printf %s "$chave" | gh secret set ANDROID_KEY_PASSWORD --repo "$repo"
base64 < "$arquivo" | tr -d '\r\n' | gh secret set ANDROID_KEYSTORE_BASE64 --repo "$repo"
gh secret list --repo "$repo" --app actions
