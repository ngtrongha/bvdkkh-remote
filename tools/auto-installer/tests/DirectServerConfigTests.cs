// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

using System;
using BVDKKH.Remote.AutoInstaller;

class DirectServerConfigTests
{
    static void Main()
    {
        string toml = Program.BuildServerConfigContent();
        if (!toml.Contains("direct-server = 'Y'"))
            throw new Exception("Server config TOML must enable direct-server = 'Y' by default.");

        if (Program.ALLOWED_DIRECT_LAN_FIREWALL_SUBNET != "10.0.0.0/255.255.0.0")
            throw new Exception("Direct IP firewall subnet must be restricted to 10.0.0.0/255.255.0.0.");

        if (Program.BLOCKED_DIRECT_NON_LAN_RANGES != "0.0.0.0-9.255.255.255,10.1.0.0-255.255.255.255")
            throw new Exception("Non-LAN block range must exclude only 10.0.0.0/16.");

        Console.WriteLine("Direct server config and firewall checks passed.");
    }
}
