set -euo pipefail

bundle=target/release/bundle
out=target/publish
name="SPS-Target-Generator-$VERSION"
rm -rf "$out"
mkdir -p "$out"
cp "$bundle"/nsis/*_"$VERSION"_x64-setup.exe "$out/$name-setup.exe"
cp "$bundle"/nsis/*_"$VERSION"_x64-setup.exe.sig "$out/exe.sig"
cp "$bundle"/msi/*_"$VERSION"_x64_en-US.msi "$out/$name.msi"
cp "$bundle"/msi/*_"$VERSION"_x64_en-US.msi.sig "$out/msi.sig"

OUT="$out" NAME="$name" node -e '
  const fs = require("fs"), { OUT, NAME, VERSION, GITHUB_REPOSITORY } = process.env;
  const file = (name, sig) => ({
    signature: fs.readFileSync(`${OUT}/${sig}`, "utf8").trim(),
    url: `https://github.com/${GITHUB_REPOSITORY}/releases/download/beta/${name}`,
  });
  const exe = file(`${NAME}-setup.exe`, "exe.sig"), msi = file(`${NAME}.msi`, "msi.sig");
  const platforms = { "windows-x86_64": exe, "windows-x86_64-nsis": exe, "windows-x86_64-msi": msi };
  const all = { version: VERSION, notes: "", pub_date: new Date().toISOString(), platforms };
  fs.writeFileSync(`${OUT}/latest.json`, JSON.stringify(all, null, 2) + "\n");
'

gh release view beta > /dev/null 2>&1 ||
  gh release create beta --prerelease --target "$GITHUB_SHA" --title "App Files"
gh release upload beta "$out/$name-setup.exe" "$out/$name.msi" --clobber
gh release upload beta "$out/latest.json" --clobber
gh release edit beta --title "App Files" --target "$GITHUB_SHA" \
  --notes "Used by the installer and by updates in the app. To get the app, use the Universal Installer."

case "$VERSION" in
*-*) ;;
*)
  gh release view installer > /dev/null 2>&1 ||
    gh release create installer --latest=false --target "$GITHUB_SHA" --title "Universal Installer"
  gh release upload installer "$out/latest.json" --clobber
  gh release edit installer --prerelease=false --latest --target "$GITHUB_SHA"
  git push --force origin "HEAD:refs/tags/installer" || echo "::warning::The installer tag was not moved"
  ;;
esac

gh release download installer --pattern latest.json --output "$out/stable.json" --clobber
gh release view beta --json assets --jq '.assets[].name' | tr -d '\r' | while read -r old; do
  if [ "$old" != latest.json ] && ! grep -qF "/$old\"" "$out/latest.json" "$out/stable.json"; then
    gh release delete-asset beta "$old" --yes < /dev/null || echo "::warning::$old was not removed"
  fi
done