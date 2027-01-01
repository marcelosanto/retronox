# Distribuição do RetroNox

A versão vem de `../capixaba-emu/scripts/nova-versao.py`. Mantenha os dois
repositórios lado a lado. Confira as alterações nos dois manifestos, nos
arquivos Cargo.lock e em android/app/build.gradle antes de publicar.

A CI e a release usam o commit indicado em `.github/core-revision`.
Ao acompanhar uma versão do core já enviada ao GitHub, atualize esse arquivo
com `git -C ../capixaba-emu rev-parse HEAD > .github/core-revision`,
sincronize Cargo.toml, Cargo.lock e a versão Android e rode
`sh scripts/verificar-versao.sh`.

## Assinatura Android

Com GitHub CLI autenticado e JDK instalado, execute localmente
`bash scripts/configurar-assinatura.sh /caminho/upload.jks`.
Confira a impressão digital do certificado de upload na Play Console.
Após confirmação, o script grava ANDROID_KEYSTORE_BASE64,
ANDROID_KEYSTORE_PASSWORD, ANDROID_KEY_ALIAS e ANDROID_KEY_PASSWORD
nos segredos do Actions de marcelosanto/retronox. Se alguma gravação
falhar, confira os nomes e execute novamente antes de enviar a tag.

## Publicação no GitHub Releases

Depois de enviar o commit do app, use a tag correspondente.

```sh
sh scripts/verificar-versao.sh v0.21.1 &&
git tag v0.21.1 &&
git push origin v0.21.1
```

A tag do core é independente e publica o pacote R36S. No RetroNox,
cada plataforma envia seus pacotes concluídos. Se uma falhar, reexecute
os jobs com falha no Actions. A publicação acrescenta os arquivos ausentes
sem substituir os que já estão na release. Use o arquivo .aab na Play Console.

## Completar o Android de uma release existente

Em Actions → Release RetroNox → Run workflow, selecione a branch main
com o workflow corrigido e informe a tag original, por exemplo `v0.21.1`.
O job manual compila somente Android com o código da tag e a revisão do
core registrada nela. O job de publicação acrescenta os pacotes ausentes.
