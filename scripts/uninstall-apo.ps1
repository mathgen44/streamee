<#
.SYNOPSIS
  Retire le filtre audio Streamee de tous les micros et remet leurs réglages d'origine.
#>
#Requires -RunAsAdministrator
[CmdletBinding()]
param([switch]$KeepData, [switch]$FromApp)

$ErrorActionPreference = 'Stop'

# Journal, utile si la fenêtre se ferme trop vite : %TEMP%\streamee-uninstall.log
try { Start-Transcript -Path (Join-Path $env:TEMP 'streamee-uninstall.log') -Force | Out-Null } catch { }

# En cas d'erreur, la fenêtre reste ouverte pour qu'on puisse la lire (lancé depuis Streamee).
# Le trap doit être au niveau du script : placé dans un bloc if, il ne s'appliquerait qu'à ce bloc.
trap {
    Write-Host ''
    Write-Host "Erreur : $_" -ForegroundColor Red
    Write-Host $_.InvocationInfo.PositionMessage -ForegroundColor DarkGray
    try { Stop-Transcript | Out-Null } catch { }
    if ($FromApp) { Read-Host 'Appuie sur Entrée pour fermer' }
    exit 1
}

$Clsid       = '{EE91D2D7-78FB-42EB-9BB7-3190B21658D2}'
$InstallDir  = Join-Path $env:ProgramFiles 'Streamee'
$DataDir     = Join-Path $env:ProgramData 'Streamee'
$CaptureRoot = 'SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture'
$BackupRoot  = 'SOFTWARE\Streamee\Backup'
$PK_SFX_COMPOSITE = '{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},13'
$PK_EFX_COMPOSITE = '{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},15'
$HKLM = [Microsoft.Win32.Registry]::LocalMachine

Write-Host '-> Arrêt du service audio' -ForegroundColor Cyan
Stop-Service -Name audiosrv -Force
try {
    $backups = $HKLM.OpenSubKey($BackupRoot)
    if ($backups) {
        foreach ($id in $backups.GetSubKeyNames()) {
            $bk = $backups.OpenSubKey($id)
            Write-Host "-> Restauration de « $($bk.GetValue('Name')) »" -ForegroundColor Cyan
            $fx = $HKLM.OpenSubKey("$CaptureRoot\$id\FxProperties", $true)
            $props = $HKLM.OpenSubKey("$CaptureRoot\$id\Properties", $true)
            if (-not $fx -or -not $props) { Write-Warning "Micro $id absent, ignoré."; continue }
            foreach ($entry in $bk.GetValueNames()) {
                if ($entry -eq 'Name') { continue }
                $parts = $entry.Split('|')
                $dest = if ($parts[0] -eq 'P') { $props } else { $fx }
                $name = $parts[1]
                if ($parts.Count -eq 3) {
                    # La valeur n'existait pas avant Streamee.
                    if ($dest.GetValueNames() -contains $name) { $dest.DeleteValue($name) }
                } else {
                    $dest.SetValue($name, $bk.GetValue($entry, $null, 'DoNotExpandEnvironmentNames'), $bk.GetValueKind($entry))
                }
            }
            # Si une chaîne composite a changé depuis, on retire au moins notre CLSID.
            foreach ($composite in @($PK_SFX_COMPOSITE, $PK_EFX_COMPOSITE)) {
                if ($fx.GetValueNames() -contains $composite) {
                    $list = @($fx.GetValue($composite)) | Where-Object { $_ -ne $Clsid }
                    $fx.SetValue($composite, [string[]]@($list), [Microsoft.Win32.RegistryValueKind]::MultiString)
                }
            }
            $fx.Close(); $props.Close(); $bk.Close()
        }
        $backups.Close()
    }

    Write-Host '-> Suppression de la déclaration de l''APO' -ForegroundColor Cyan
    foreach ($k in @("SOFTWARE\Classes\AudioEngine\AudioProcessingObjects\$Clsid", "SOFTWARE\Classes\CLSID\$Clsid", 'SOFTWARE\Streamee')) {
        if ($HKLM.OpenSubKey($k)) { $HKLM.DeleteSubKeyTree($k) }
    }
    if (Test-Path $InstallDir) { Remove-Item -Recurse -Force $InstallDir }
    if (-not $KeepData -and (Test-Path $DataDir)) { Remove-Item -Recurse -Force $DataDir -ErrorAction SilentlyContinue }
}
finally {
    Write-Host '-> Redémarrage du service audio' -ForegroundColor Cyan
    Start-Service -Name audiosrv
}
Write-Host 'Streamee est désinstallé de tous les micros.' -ForegroundColor Green
try { Stop-Transcript | Out-Null } catch { }
if ($FromApp) { Start-Sleep -Seconds 3 }
