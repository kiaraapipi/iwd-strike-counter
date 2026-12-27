#Requires -Version 5.1
param(
    [string]$ProgramPath = (Join-Path $PSScriptRoot "..\target\release\iwd-clicker-counter.exe"),
    [switch]$Apply,
    [switch]$IncludeMdns
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

# Previsualisation par defaut : aucune regle n'est creee, modifiee ou supprimee.
# -Apply cree uniquement les regles absentes, apres elevation explicite par l'utilisateur.
# Le port HTTP est dynamique (0.0.0.0:0 puis port annonce en SRV) : une regle par
# port fixe serait donc incorrecte. La regle TCP cite le programme exact et Any.

if ([System.Environment]::OSVersion.Platform -ne [System.PlatformID]::Win32NT) {
    throw "Ce script est reserve a Windows."
}

if (-not (Get-Command New-NetFirewallRule -ErrorAction SilentlyContinue)) {
    throw "Le module NetSecurity de Windows est indisponible."
}

$resolvedProgram = Resolve-Path -LiteralPath $ProgramPath
$program = $resolvedProgram.ProviderPath
if ([System.IO.Path]::GetExtension($program) -ne ".exe") {
    throw "ProgramPath doit designer le binaire iwd-clicker-counter.exe."
}

$tcpRule = "iWD Strike Counter V2 - TCP programme"
$mdnsRule = "iWD Strike Counter V2 - mDNS UDP 5353 programme"
$description = "Autorise les pairs V2 du LAN Prive. Port HTTP dynamique annonce en DNS-SD SRV. Regle preparee manuellement, non testee."

function ConvertTo-PowerShellLiteral([string]$Value) {
    return "'" + $Value.Replace("'", "''") + "'"
}

function Test-ExistingRule([string]$Name) {
    return @((Get-NetFirewallRule -DisplayName $Name -ErrorAction SilentlyContinue)).Count -gt 0
}

$conflicts = @()
if (Test-ExistingRule $tcpRule) {
    $conflicts += $tcpRule
}
if ($IncludeMdns -and (Test-ExistingRule $mdnsRule)) {
    $conflicts += $mdnsRule
}

$tcpCommand = "New-NetFirewallRule -DisplayName " + (ConvertTo-PowerShellLiteral $tcpRule) +
    " -Program " + (ConvertTo-PowerShellLiteral $program) +
    " -Profile Private -Direction Inbound -Action Allow -Protocol TCP -LocalPort Any"
$mdnsCommand = "New-NetFirewallRule -DisplayName " + (ConvertTo-PowerShellLiteral $mdnsRule) +
    " -Program " + (ConvertTo-PowerShellLiteral $program) +
    " -Profile Private -Direction Inbound -Action Allow -Protocol UDP -LocalPort 5353"

if (-not $Apply) {
    Write-Output "PREVISUALISATION UNIQUEMENT : aucune regle pare-feu n'a ete modifiee."
    Write-Output "Programme exact : $program"
    Write-Output "Profil : Private ; direction : Inbound ; action : Allow."
    Write-Output "TCP : LocalPort Any, car le port HTTP change a chaque lancement."
    Write-Output $tcpCommand
    if ($IncludeMdns) {
        Write-Output "Option mDNS demandee, regle UDP/5353 separee :"
        Write-Output $mdnsCommand
    } else {
        Write-Output "mDNS UDP/5353 non inclus. Ajouter -IncludeMdns seulement si la recette LAN le justifie."
    }
    if ($conflicts.Count -gt 0) {
        Write-Warning "Regles deja presentes, aucun ecrasement automatique prevu : $($conflicts -join ', ')"
    }
    Write-Output "Pour appliquer apres revue : powershell -File scripts/Show-IwdFirewallRule.ps1 -ProgramPath '...' -Apply"
    exit 0
}

$identity = [System.Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object System.Security.Principal.WindowsPrincipal($identity)
if (-not $principal.IsInRole([System.Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw "Relancer dans un terminal Administrateur pour utiliser -Apply."
}
if ($conflicts.Count -gt 0) {
    throw "Regle(s) deja presente(s) : $($conflicts -join ', '). Inspection et suppression manuelles requises ; ce script ne les modifie pas."
}

$tcpParameters = @{
    DisplayName = $tcpRule
    Program = $program
    Profile = "Private"
    Direction = "Inbound"
    Action = "Allow"
    Protocol = "TCP"
    LocalPort = "Any"
    Description = $description
}
New-NetFirewallRule @tcpParameters | Out-Null
Write-Output "Regle TCP creee pour $program en profil Prive."

if ($IncludeMdns) {
    $mdnsParameters = @{
        DisplayName = $mdnsRule
        Program = $program
        Profile = "Private"
        Direction = "Inbound"
        Action = "Allow"
        Protocol = "UDP"
        LocalPort = 5353
        Description = "Option mDNS separee, a valider pendant la recette LAN. Non testee."
    }
    New-NetFirewallRule @mdnsParameters | Out-Null
    Write-Output "Regle UDP/5353 creee pour $program en profil Prive."
}

Write-Output "Regles creees non testees. Executer la recette LAN avant de conclure."
