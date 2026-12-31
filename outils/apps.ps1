# Les applications de cette machine : identité, point d'entrée du manifeste, alias, et ce que le menu Démarrer en dit.
$menu=@{}; $s=New-Object -ComObject Shell.Application
foreach($i in $s.NameSpace('shell:AppsFolder').Items()){ if($i.Path -like '*!*'){ $menu[$i.Path]=@($i.Name,$i.ExtendedProperty('System.AppUserModel.HostEnvironment'),$i.ExtendedProperty('System.AppUserModel.PackageInstallPath')) } }
$r=foreach($p in Get-AppxPackage){ try{$m=[xml](Get-Content -Raw -LiteralPath (Join-Path $p.InstallLocation 'AppxManifest.xml') -ErrorAction Stop)}catch{continue}
 foreach($a in $m.Package.Applications.Application){ if(!$a){continue}; $id="$($p.PackageFamilyName)!$($a.Id)"; if(!$menu.ContainsKey($id)){continue}
  $al=@($a.Extensions.ChildNodes | ?{$_.Category -like '*appExecutionAlias'} | %{$_.AppExecutionAlias.ChildNodes.Alias})
  $pr=@($a.Extensions.ChildNodes | ?{$_.Category -like '*protocol'} | %{$_.Protocol.Name})
  [pscustomobject]@{id=$id;nom=$menu[$id][0];hote=$menu[$id][1];entree=$a.EntryPoint;comportement=$a.GetAttribute('RuntimeBehavior','http://schemas.microsoft.com/appx/manifest/uap/windows10/10');confiance=$a.GetAttribute('TrustLevel','http://schemas.microsoft.com/appx/manifest/uap/windows10/10');exe=$a.Executable;alias=$al;protocoles=$pr;version="$($p.Version)"} } }
ConvertTo-Json @($r) -Depth 4 -Compress
