// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

using System;
using System.IO;
using BVDKKH.Remote.AutoInstaller;

class DeviceIdentityTests
{
    static void Check(bool condition, string message)
    {
        if (!condition) throw new Exception(message);
    }

    static string Config(string root, string app)
    {
        return Path.Combine(root, app, "config", app + ".toml");
    }

    static void Write(string path, string content)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path));
        File.WriteAllText(path, content);
    }

    static void Main()
    {
        string temp = Path.Combine(Path.GetTempPath(), "bvdkkh-identity-tests-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(temp);
        try
        {
            string service = Path.Combine(temp, "service");
            string user = Path.Combine(temp, "user");
            string[] roots = { service, user };
            DeviceIdentity.Preserve(roots);
            Check(!Directory.Exists(service) && !Directory.Exists(user), "Fresh install must not invent an identity");

            string oldIdentity = "id = ''\r\nenc_id = '00encrypted-service-id'\r\npassword = 'encrypted-password'\r\nsalt = 'salt'\r\nkey_pair = ['secret', 'public']\r\n";
            string legacy = Config(service, "BVĐKKH - Remote");
            Write(legacy, oldIdentity);
            string userConfig = Config(user, "BVDKKH-Remote");
            string portableIdentity = "id = '232130235'\r\n";
            Write(userConfig, portableIdentity);
            DeviceIdentity.Preserve(roots);
            Check(File.ReadAllText(Config(service, "BVDKKH-Remote")) == oldIdentity, "Legacy service identity must migrate");
            Check(File.ReadAllText(userConfig) == oldIdentity, "Service and user must share the installed identity");
            Check(File.ReadAllText(legacy) == oldIdentity, "Legacy source must remain intact");
            string[] backups = Directory.GetFiles(Path.GetDirectoryName(userConfig), "*.before-upgrade.bak");
            Check(backups.Length == 1 && File.ReadAllText(backups[0]) == portableIdentity, "Conflicting user identity must be backed up");
            DeviceIdentity.Preserve(roots);
            Check(Directory.GetFiles(Path.GetDirectoryName(userConfig), "*.before-upgrade.bak").Length == 1, "Repeated upgrades must be idempotent");

            string canonicalIdentity = "id = '1745900889'\nenc_id = ''\n";
            Write(Config(service, "BVDKKH-Remote"), canonicalIdentity);
            DeviceIdentity.Preserve(roots);
            Check(File.ReadAllText(userConfig) == canonicalIdentity, "Existing canonical service ID must win over legacy files");

            string emptyRoot = Path.Combine(temp, "empty");
            string fallbackRoot = Path.Combine(temp, "fallback");
            Write(Config(emptyRoot, "BVDKKH-Remote"), "id = ''\nenc_id = ''\n[unrelated]\nid = 'not-an-identity'\n");
            Write(Config(fallbackRoot, "RustDesk"), "id = '987654321'\n");
            DeviceIdentity.Preserve(new[] { emptyRoot, fallbackRoot });
            Check(File.ReadAllText(Config(emptyRoot, "BVDKKH-Remote")) == "id = '987654321'\n", "Empty identity must fall back to a real legacy identity");

            string lockedRoot = Path.Combine(temp, "locked");
            string lockedConfig = Config(lockedRoot, "BVDKKH-Remote");
            Write(lockedConfig, portableIdentity);
            bool replaceFailed = false;
            using (File.Open(lockedConfig, FileMode.Open, FileAccess.Read, FileShare.Read))
            {
                try { DeviceIdentity.Preserve(new[] { service, lockedRoot }); }
                catch (IOException) { replaceFailed = true; }
            }
            Check(replaceFailed && File.ReadAllText(lockedConfig) == portableIdentity, "Locked destination must fail without losing its identity");
            Check(Directory.GetFiles(Path.GetDirectoryName(lockedConfig), "*.tmp").Length == 0, "Failed replacement must clean up staging files");

            string blockedRoot = Path.Combine(temp, "blocked");
            Directory.CreateDirectory(blockedRoot);
            File.WriteAllText(Path.Combine(blockedRoot, "BVDKKH-Remote"), "block directory creation");
            bool failed = false;
            try { DeviceIdentity.Preserve(new[] { service, blockedRoot }); }
            catch (IOException) { failed = true; }
            Check(failed, "Failed identity migration must abort the upgrade");
            Check(File.ReadAllText(Config(service, "BVDKKH-Remote")) == canonicalIdentity, "Write failure must preserve source identity");
            Console.WriteLine("PASS: fresh install, encrypted legacy ID, service priority, backup, repeat upgrade, empty config fallback, locked destination, migration failure");
        }
        finally
        {
            Directory.Delete(temp, true);
        }
    }
}
