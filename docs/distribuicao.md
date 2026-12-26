# Distribuição do RetroNox

A versão vem de `../capixaba-emu/scripts/nova-versao.py`. Mantenha os dois
repositórios lado a lado. Confira as alterações nos dois manifestos, nos
arquivos Cargo.lock e em android/app/build.gradle antes de publicar.

A CI usa o core da main quando a versão e a crate capixaba-frontend
correspondem ao app. Se necessário, tenta dev. O comando
`sh scripts/verificar-versao.sh` valida a cópia local.

## Release

1. Configure no repositório **retronox** os segredos ANDROID_KEYSTORE_BASE64,
   ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS e ANDROID_KEY_PASSWORD.
   Use a chave de upload já cadastrada para o aplicativo.
2. Confira a tag com `sh scripts/verificar-versao.sh v0.20.5`, substituindo
   a versão pela atual. Use a versão exibida sem hífen antes da letra.
3. Publique primeiro a tag no core. Depois publique a mesma tag no app.
   A tag do core também aciona a distribuição do R36S.
4. A release do app exige APK e AAB assinados, AppImage e ZIP Windows.
   Se um job falhar, confira seu log e reexecute os jobs com falha.
   O envio à Play Console continua separado.
