# Trois écrans de plus sur la machine d'essai : l'exemple d'écran virtuel de Microsoft, fabriqué et signé ici, pour cette machine jetable seulement.
set -x
R="$PWD"; mkdir -p "$R/prog" ../ws && cd ../ws
git clone -q --depth 1 --filter=blob:none --sparse https://github.com/microsoft/Windows-driver-samples . && git sparse-checkout set video/IndirectDisplay
ls; cat packages.config; head -40 Directory.Build.props
nuget restore packages.config -PackagesDirectory packages 2>&1 | tail -5; ls packages
MS=$("/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe" -latest -find 'MSBuild\**\Bin\amd64\MSBuild.exe' | head -1)
ls "/c/Program Files (x86)/Windows Kits/10/Include"
find packages -iname 'stampinf.exe' -o -iname 'inf2cat.exe' -o -iname 'signtool.exe'
for a in x86 x64; do s=$(find packages -ipath "*/$a/stampinf.exe" | head -1); [ -n "$s" ] && cp "$s" /c/Windows/System32/ && cp "$s" /c/Windows/SysWOW64/; done
sed -i 's/<TreatWarningAsError>true/<TreatWarningAsError>false/' video/IndirectDisplay/*/*.vcxproj; export MSYS2_ENV_CONV_EXCL='_CL_' _CL_='/WX- /analyze-'
"$MS" video/IndirectDisplay/IddSampleDriver.sln -m -v:m -p:Configuration=Release -p:Platform=x64 -p:SignMode=Off -p:EnableInf2cat=false -p:RunCodeAnalysis=false -p:EnablePREfast=false -p:TreatWarningAsError=false -p:ApiValidator_Enable=false -p:PreferredToolArchitecture=x64 2>&1 | tail -25
find video/IndirectDisplay \( -name '*.exe' -o -name '*.cat' -o -name '*.cer' -o -name '*.inf' -o -name '*.dll' \) | grep -i release
# Le catalogue et la signature, à la main.
P=$PWD/paquet; mkdir -p "$P"; cp "$(find video/IndirectDisplay -name 'IddSampleDriver.dll' | head -1)" "$P/"
cp "$(find video/IndirectDisplay -ipath '*release*' -name 'IddSampleDriver.inf' | head -1)" "$P/"
MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL="*" "$(find packages -iname inf2cat.exe | head -1)" "/driver:$(cygpath -w "$P")" /os:10_X64,ServerRS5_X64 /verbose 2>&1 | tail -8
powershell -NoProfile -Command "\$c=New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Essai ecran virtuel' -CertStoreLocation Cert:\LocalMachine\My; Export-Certificate -Cert \$c -FilePath '$(cygpath -w "$P")\e.cer'; foreach (\$f in 'IddSampleDriver.dll','iddsampledriver.cat') { Set-AuthenticodeSignature -FilePath (Join-Path '$(cygpath -w "$P")' \$f) -Certificate \$c -HashAlgorithm SHA256 | Format-List Status,StatusMessage }"
ls -l "$P"
C=$P/e.cer; I=$P
certutil -addstore -f Root "$(cygpath -w "$C")" | tail -1; certutil -addstore -f TrustedPublisher "$(cygpath -w "$C")" | tail -1
pnputil //add-driver "$(cygpath -w "$I")\\IddSampleDriver.inf" //install | tail -6
cp "$(find video/IndirectDisplay -name 'IddSampleApp.exe' | grep -i release | head -1)" "$R/prog/ecrans.exe"
true
