// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

using System;
using System.IO;
using BVDKKH.Remote.AutoInstaller;

class InstallerSourceTests
{
    static void Main()
    {
        string baseDir = AppDomain.CurrentDomain.BaseDirectory;
        string suffix = Guid.NewGuid().ToString("N");
        string lanDir = Path.Combine(baseDir, suffix);
        Directory.CreateDirectory(lanDir);
        string localFile = Path.Combine(baseDir, "rustdesk-1.5.14-x86_64-" + suffix + ".exe");
        string lanFile = Path.Combine(lanDir, "rustdesk-1.5.19-x86_64.exe");
        string win7File = Path.Combine(lanDir, "rustdesk-1.5.19-x86-sciter.exe");
        try
        {
            foreach (string path in new[] { localFile, lanFile, win7File })
            {
                using (new FileStream(path, FileMode.CreateNew)) { }
            }
            Program.LanSharePath = lanDir;
            bool fromLan;
            var info = new Program.DeviceInfo { Arch = "x64", IsWin10OrLater = true };
            if (Program.ResolveOfflineInstallerFile(info, out fromLan) != lanFile || !fromLan)
                throw new Exception("The LAN package should win over a bundled package.");

            info.IsWin10OrLater = false;
            foreach (string arch in new[] { "x64", "x86" })
            {
                info.Arch = arch;
                if (Program.ResolveOfflineInstallerFile(info, out fromLan) != win7File || !fromLan)
                    throw new Exception("Windows 7 should select the compatible LAN package for " + arch);
            }

            info.Arch = "x64";
            info.IsWin10OrLater = true;
            Program.LanSharePath = Path.Combine(lanDir, "missing");
            if (Program.ResolveOfflineInstallerFile(info, out fromLan) != localFile || fromLan)
                throw new Exception("The bundled package should be used when LAN is unavailable.");

            File.Delete(localFile);
            if (Program.ResolveOfflineInstallerFile(info, out fromLan) != null || fromLan)
                throw new Exception("GitHub fallback requires both offline sources to be unavailable.");

            Console.WriteLine("Installer source checks passed.");
        }
        finally
        {
            File.Delete(localFile);
            File.Delete(lanFile);
            File.Delete(win7File);
            Directory.Delete(lanDir);
        }
    }
}
