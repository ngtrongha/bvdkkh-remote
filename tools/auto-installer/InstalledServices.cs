// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.ServiceProcess;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace BVDKKH.Remote.AutoInstaller
{
    static class InstalledServices
    {
        const string CurrentName = "BVDKKH-Remote";
        static readonly string[] Names = {
            CurrentName, "BVĐKKH - Remote", "BVDKKH - Remote", "rustdesk", "RustDesk Service"
        };
        static readonly string[] Executables = {
            "BVDKKH-Remote.exe", "BVĐKKH - Remote.exe", "BVDKKH - Remote.exe",
            "rustdesk.exe", "rustdesk-x64.exe", "rustdesk-x86.exe"
        };

        static string Executable(string imagePath)
        {
            var match = Regex.Match(imagePath ?? "", @"^\s*(?:""([^""]+)""|(.+?\.exe)(?=\s|$))", RegexOptions.IgnoreCase);
            return match.Groups[1].Success ? match.Groups[1].Value : match.Groups[2].Value;
        }

        internal static bool IsRelated(string name, string imagePath)
        {
            foreach (string known in Names)
                if (string.Equals(name, known, StringComparison.OrdinalIgnoreCase)) return true;
            string executable = Path.GetFileName(Executable(imagePath));
            foreach (string known in Executables)
                if (string.Equals(executable, known, StringComparison.OrdinalIgnoreCase)) return true;
            return false;
        }

        static Dictionary<string, string> FindRelated()
        {
            var services = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            using (var root = Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services"))
            {
                if (root == null) throw new InvalidOperationException("Khong doc duoc danh sach Windows Services.");
                foreach (string name in root.GetSubKeyNames())
                    using (var key = root.OpenSubKey(name))
                    {
                        if (key == null) continue;
                        string imagePath = key.GetValue("ImagePath") as string;
                        if (IsRelated(name, imagePath)) services.Add(name, imagePath);
                    }
            }
            return services;
        }

        public static void Cleanup()
        {
            Cleanup(FindRelated().Keys, name => RunSc("config", name), Stop, name => RunSc("delete", name));
        }

        internal static void Cleanup(IEnumerable<string> names, Action<string> disable, Action<string> stop, Action<string> delete)
        {
            foreach (string name in names)
            {
                bool legacy = !string.Equals(name, CurrentName, StringComparison.OrdinalIgnoreCase);
                // Disable first so service recovery or a reboot cannot restart an obsolete installation.
                if (legacy) disable(name);
                stop(name);
                if (legacy) delete(name);
            }
        }

        static void Stop(string name)
        {
            using (var service = new ServiceController(name))
            {
                try
                {
                    service.Refresh();
                    if (service.Status == ServiceControllerStatus.Stopped) return;
                    if (service.Status != ServiceControllerStatus.StopPending) service.Stop();
                    service.WaitForStatus(ServiceControllerStatus.Stopped, TimeSpan.FromSeconds(30));
                }
                catch (InvalidOperationException ex)
                {
                    var win32 = ex.InnerException as Win32Exception;
                    if (win32 == null || win32.NativeErrorCode != 1060) throw;
                }
            }
        }

        static void RunSc(string action, string name)
        {
            if (name.IndexOf('"') >= 0) throw new InvalidOperationException("Ten service khong hop le: " + name);
            var start = new ProcessStartInfo {
                FileName = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "sc.exe"),
                Arguments = action + " \"" + name + "\"" + (action == "config" ? " start= disabled" : ""),
                UseShellExecute = false,
                CreateNoWindow = true
            };
            using (var process = Process.Start(start))
            {
                if (process == null) throw new InvalidOperationException("Khong chay duoc sc.exe.");
                if (!process.WaitForExit(15000))
                {
                    process.Kill();
                    throw new InvalidOperationException("Qua thoi gian don service " + name);
                }
                if (process.ExitCode != 0 && process.ExitCode != 1060)
                    throw new InvalidOperationException("Khong the " + action + " service " + name + "; ma loi " + process.ExitCode + ". Neu service cho xoa, hay dong Services hoac khoi dong lai Windows.");
            }
        }

        public static void VerifySingleService(string mainExe)
        {
            VerifySingleService(FindRelated(), mainExe, name => {
                using (var service = new ServiceController(name)) return service.Status == ServiceControllerStatus.Running;
            });
        }

        internal static void VerifySingleService(IDictionary<string, string> services, string mainExe, Func<string, bool> isRunning)
        {
            string imagePath;
            if (services.Count != 1 || !services.TryGetValue(CurrentName, out imagePath))
                throw new InvalidOperationException("Chua dam bao chi con mot service BVDKKH-Remote. Service hien co: " + string.Join(", ", services.Keys));
            string executable = Environment.ExpandEnvironmentVariables(Executable(imagePath));
            if (string.IsNullOrEmpty(executable) || !string.Equals(Path.GetFullPath(executable), Path.GetFullPath(mainExe), StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException("Service BVDKKH-Remote khong tro den chuong trinh vua cai dat.");
            if (!isRunning(CurrentName))
                throw new InvalidOperationException("Service BVDKKH-Remote chua chay.");
        }
    }
}
