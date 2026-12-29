# Trois écrans de plus sur la machine d'essai : l'exemple d'écran virtuel de Microsoft, fabriqué et signé ici, pour cette machine jetable seulement.
set -x
R="$PWD"; mkdir -p "$R/prog" ../ws && cd ../ws
git clone -q --depth 1 --filter=blob:none --sparse https://github.com/microsoft/Windows-driver-samples . && git sparse-checkout set video/IndirectDisplay
ls; cat packages.config; head -40 Directory.Build.props
nuget restore packages.config -PackagesDirectory packages 2>&1 | tail -5; ls packages
MS=$("/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe" -latest -find 'MSBuild\**\Bin\MSBuild.exe' | head -1)
ls "/c/Program Files (x86)/Windows Kits/10/Include"
"$MS" video/IndirectDisplay/IddSampleDriver.sln -m -v:m -p:Configuration=Release -p:Platform=x64 2>&1 | tail -25
find video/IndirectDisplay \( -name '*.exe' -o -name '*.cat' -o -name '*.cer' -o -name '*.inf' -o -name '*.dll' \) | grep -i release
C=$(find video/IndirectDisplay -name '*.cer' | head -1); I=$(find video/IndirectDisplay -path '*elease*' -name '*.cat' -printf '%h\n' | head -1)
certutil -addstore -f Root "$(cygpath -w "$C")" | tail -1; certutil -addstore -f TrustedPublisher "$(cygpath -w "$C")" | tail -1
pnputil //add-driver "$(cygpath -w "$I")\\IddSampleDriver.inf" //install | tail -6
cp "$(find video/IndirectDisplay -name 'IddSampleApp.exe' | grep -i release | head -1)" "$R/prog/ecrans.exe"
true
