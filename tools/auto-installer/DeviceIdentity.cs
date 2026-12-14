// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

using System;
using System.Collections.Generic;
using System.IO;
using System.Text.RegularExpressions;

namespace BVDKKH.Remote.AutoInstaller
{
    static class DeviceIdentity
    {
        private static readonly string[] AppNames = {
            "BVDKKH-Remote", "BVĐKKH - Remote", "BVDKKH - Remote", "RustDesk"
        };

        public static IEnumerable<string> ConfigRoots()
        {
            string windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
            string serviceRoot = Path.Combine(windows, @"ServiceProfiles\LocalService\AppData\Roaming");
            string userRoot = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
            var roots = new List<string> {
                serviceRoot,
                Path.Combine(windows, @"System32\config\systemprofile\AppData\Roaming"),
                Path.Combine(windows, @"SysWOW64\config\systemprofile\AppData\Roaming"),
                Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData),
                userRoot
            };
            string users = Path.Combine(Path.GetPathRoot(Environment.SystemDirectory), "Users");
            if (Directory.Exists(users))
                foreach (string profile in Directory.GetDirectories(users))
                    roots.Add(Path.Combine(profile, @"AppData\Roaming"));

            var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            foreach (string root in roots)
            {
                if (string.IsNullOrEmpty(root) || !seen.Add(root)) continue;
                if (root == serviceRoot || root == userRoot)
                {
                    yield return root;
                    continue;
                }
                foreach (string name in AppNames)
                    if (File.Exists(Path.Combine(root, name, "config", name + ".toml")))
                    {
                        yield return root;
                        break;
                    }
            }
        }

        public static void Preserve(IEnumerable<string> configRoots)
        {
            var roots = new List<string>(configRoots);
            byte[] identity = null;
            string content = null;
            // The service owns the installed ID; user profiles can contain a different portable ID.
            foreach (string root in roots)
            {
                foreach (string name in AppNames)
                {
                    string path = Path.Combine(root, name, "config", name + ".toml");
                    if (!File.Exists(path)) continue;
                    string candidate = File.ReadAllText(path);
                    // Identity keys are top-level; preserve the whole file, including encrypted ID and keys.
                    string topLevel = Regex.Split(candidate, @"(?m)^[ \t]*\[")[0];
                    if (!Regex.IsMatch(topLevel, @"(?m)^[ \t]*(?:enc_id|id)[ \t]*=[ \t]*(['""])[^'""\r\n]+\1[ \t]*(?:#.*)?\r?$")) continue;
                    identity = File.ReadAllBytes(path);
                    content = candidate;
                    break;
                }
                if (identity != null) break;
            }
            if (identity == null) return;

            foreach (string root in roots)
            {
                string destination = Path.Combine(root, AppNames[0], "config", AppNames[0] + ".toml");
                if (File.Exists(destination) && File.ReadAllText(destination) == content) continue;
                Directory.CreateDirectory(Path.GetDirectoryName(destination));
                string staged = destination + "." + Guid.NewGuid().ToString("N") + ".tmp";
                try
                {
                    File.WriteAllBytes(staged, identity);
                    if (File.Exists(destination))
                        File.Replace(staged, destination, destination + "." + Guid.NewGuid().ToString("N") + ".before-upgrade.bak");
                    else
                        File.Move(staged, destination);
                }
                finally
                {
                    if (File.Exists(staged)) File.Delete(staged);
                }
            }
        }
    }
}
