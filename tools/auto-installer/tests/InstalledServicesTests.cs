// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

using System;
using System.Collections.Generic;
using BVDKKH.Remote.AutoInstaller;

class InstalledServicesTests
{
    static void Check(bool condition, string message)
    {
        if (!condition) throw new Exception(message);
    }

    static void Reject(Action action, string message)
    {
        try { action(); }
        catch (InvalidOperationException) { return; }
        throw new Exception(message);
    }

    static void Main()
    {
        foreach (string name in new[] { "BVDKKH-Remote", "BVĐKKH - Remote", "BVDKKH - Remote", "RustDesk", "RustDesk Service" })
            Check(InstalledServices.IsRelated(name, null), "Legacy name was missed: " + name);
        foreach (string executable in new[] { "BVDKKH-Remote.exe", "BVĐKKH - Remote.exe", "BVDKKH - Remote.exe", "rustdesk.exe", "rustdesk-x64.exe", "rustdesk-x86.exe" })
        {
            Check(InstalledServices.IsRelated("CustomService", "\"C:\\Program Files\\Remote\\" + executable + "\" --service"), "Quoted custom service was missed");
            Check(InstalledServices.IsRelated("CustomService", "C:\\Program Files\\Remote\\" + executable + " --service"), "Unquoted custom service was missed");
        }
        Check(!InstalledServices.IsRelated("OtherService", "\"C:\\Tools\\other.exe\" --label rustdesk.exe"), "Arguments must not identify an unrelated service");
        Check(!InstalledServices.IsRelated("OtherService", "C:\\RustDesk\\other.exe --service"), "Folder name must not identify an unrelated service");
        Check(!InstalledServices.IsRelated("OtherService", "\"C:\\Tools\\not-rustdesk.exe\""), "Executable match must be exact");
        Check(!InstalledServices.IsRelated("OtherService", null), "Missing ImagePath must not match");

        var actions = new List<string>();
        InstalledServices.Cleanup(new[] { "RustDesk", "BVDKKH-Remote", "CustomLegacy" },
            name => actions.Add("disable:" + name), name => actions.Add("stop:" + name), name => actions.Add("delete:" + name));
        Check(string.Join(",", actions) == "disable:RustDesk,stop:RustDesk,delete:RustDesk,stop:BVDKKH-Remote,disable:CustomLegacy,stop:CustomLegacy,delete:CustomLegacy", "Cleanup must disable, stop, then delete legacy services and retain canonical registration");
        actions.Clear();
        Reject(() => InstalledServices.Cleanup(new[] { "RustDesk", "BVDKKH-Remote" },
            name => actions.Add("disable"), name => { throw new InvalidOperationException("stop timeout"); }, name => actions.Add("delete")),
            "Stop failure must abort cleanup");
        Check(string.Join(",", actions) == "disable", "A service that failed to stop must not be deleted or ignored");
        Reject(() => InstalledServices.Cleanup(new[] { "RustDesk" },
            name => { throw new InvalidOperationException("access denied"); }, name => actions.Add("stop"), name => actions.Add("delete")),
            "Disable failure must abort cleanup");
        Reject(() => InstalledServices.Cleanup(new[] { "RustDesk" }, name => { }, name => { },
            name => { throw new InvalidOperationException("delete failed"); }), "Delete failure must abort cleanup");

        const string executablePath = @"C:\Program Files\BVDKKH-Remote\BVDKKH-Remote.exe";
        var services = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase) {
            { "BVDKKH-Remote", "\"" + executablePath + "\" --service" }
        };
        InstalledServices.VerifySingleService(services, executablePath, name => true);
        Reject(() => InstalledServices.VerifySingleService(services, executablePath, name => false), "Stopped canonical service must fail verification");
        Reject(() => InstalledServices.VerifySingleService(services, @"C:\Different\BVDKKH-Remote.exe", name => true), "Wrong installed executable must fail verification");
        services.Add("RustDesk", @"C:\RustDesk\rustdesk.exe --service");
        Reject(() => InstalledServices.VerifySingleService(services, executablePath, name => true), "Two running services must fail verification");
        Reject(() => InstalledServices.VerifySingleService(services, executablePath, name => name == "BVDKKH-Remote"), "Stopped legacy registrations must also be removed");
        services.Remove("BVDKKH-Remote");
        Reject(() => InstalledServices.VerifySingleService(services, executablePath, name => true), "A legacy service alone must fail verification");
        services.Clear();
        Reject(() => InstalledServices.VerifySingleService(services, executablePath, name => true), "Missing service must fail verification");
        Console.WriteLine("PASS: service discovery, custom service names, cleanup order, cleanup failures, single service/path/running verification");
    }
}
