# Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
# Project: BVĐKKH - Remote
# Author: Nguyễn Trọng Hà
param([Parameter(Mandatory=$true)][string]$LogPath)

$ErrorActionPreference = 'Stop'
$failed = $false
$configured = 0
function Write-WolLog([string]$Message) {
    Add-Content -LiteralPath $LogPath -Value ("WOL: " + $Message) -Encoding UTF8
}

try {
    $powerPath = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power'
    if (Test-Path $powerPath) {
        Set-ItemProperty -Path $powerPath -Name HiberbootEnabled -Value 0 -Type DWord
        if ((Get-ItemProperty -Path $powerPath -Name HiberbootEnabled).HiberbootEnabled -ne 0) {
            throw 'Fast Startup verification failed.'
        }
    }
    Write-WolLog 'Fast Startup disabled (or unavailable on this Windows version).'
} catch { $failed = $true; Write-WolLog $_.Exception.Message }

try {
    $adapters = @(Get-WmiObject Win32_NetworkAdapter -Filter 'PhysicalAdapter=True')
    $wakeDevices = @(Get-WmiObject -Namespace root\wmi -Class MSPower_DeviceWakeEnable)
    foreach ($nic in $adapters) {
        # Ethernet only: avoid modifying Wi-Fi, virtual adapters, and unrelated devices.
        if ($nic.AdapterTypeID -ne 0 -or -not $nic.PNPDeviceID) { continue }
        try {
            $magicEnabled = $false
            if (Get-Command Get-NetAdapterAdvancedProperty -ErrorAction SilentlyContinue) {
                $properties = @(Get-NetAdapterAdvancedProperty -InterfaceDescription $nic.Name -AllProperties)
                foreach ($property in $properties) {
                    if ($property.RegistryKeyword -eq '*WakeOnMagicPacket') {
                        Set-NetAdapterAdvancedProperty -InterfaceDescription $nic.Name -RegistryKeyword '*WakeOnMagicPacket' -RegistryValue 1 -NoRestart
                        $actual = Get-NetAdapterAdvancedProperty -InterfaceDescription $nic.Name -RegistryKeyword '*WakeOnMagicPacket'
                        $magicEnabled = ([string]$actual.RegistryValue -eq '1')
                    }
                }
            } else {
                # Windows 7: change only a setting already exposed by the driver.
                $classPath = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}'
                foreach ($key in Get-ChildItem $classPath) {
                    $settings = Get-ItemProperty $key.PSPath
                    if ($settings.NetCfgInstanceId -ne $nic.GUID) { continue }
                    foreach ($keyword in @('*WakeOnMagicPacket', 'WakeOnMagicPacket')) {
                        if ($null -ne $settings.PSObject.Properties[$keyword]) {
                            Set-ItemProperty $key.PSPath -Name $keyword -Value '1'
                            $magicEnabled = ((Get-ItemProperty $key.PSPath).$keyword -eq '1')
                        }
                    }
                }
            }
            $wakeEnabled = $false
            foreach ($device in $wakeDevices) {
                if ($device.InstanceName.StartsWith($nic.PNPDeviceID + '_', [StringComparison]::OrdinalIgnoreCase)) {
                    $device.Enable = $true
                    $null = $device.Put()
                    $device.Get()
                    $wakeEnabled = [bool]$device.Enable
                }
            }
            if (-not $magicEnabled -or -not $wakeEnabled) {
                throw ('Driver does not expose/confirm Magic Packet and wake permission: ' + $nic.Name)
            }
            $configured++
            Write-WolLog ('Verified Magic Packet and wake permission: ' + $nic.Name)
        } catch { $failed = $true; Write-WolLog $_.Exception.Message }
    }
} catch { $failed = $true; Write-WolLog $_.Exception.Message }

if ($configured -eq 0) { $failed = $true; Write-WolLog 'No Ethernet adapter verified for WOL.' }
Write-WolLog 'BIOS/UEFI WOL and hardware support must be checked separately. A restart may be required.'
if ($failed) { exit 1 }
exit 0
