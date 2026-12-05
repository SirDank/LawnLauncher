// LawnLauncher — Headless .NET Framework 4.8 Frosty Worker Entry Point
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// SPDX-License-Identifier: GPL-3.0-only

using System;
using System.Collections.Generic;
using System.IO;
using System.Web.Script.Serialization;

namespace LawnLauncher.FrostyWorker
{
    internal static class Program
    {
        public static int Main(string[] args)
        {
            var baseDir = AppDomain.CurrentDomain.BaseDirectory;
            var compiler = new Gw1FrostyCompiler(baseDir);

            if (args.Length == 0 || HasFlag(args, "--self-test"))
            {
                NdjsonProtocol.Emit(new NdjsonEvent
                {
                    EventType = "self_test",
                    Stage = "ready",
                    Percent = 100,
                    Ok = true,
                    Message = "gw1-frosty-worker (.NET Framework 4.8) handshake OK",
                    WorkerVersion = NdjsonProtocol.WorkerVersion,
                    FrostyAssembliesPresent = compiler.HasFrostyAssemblies()
                });
                return 0;
            }

            if (HasFlag(args, "--compile"))
            {
                var gameDir = GetArg(args, "--game-dir") ?? "";
                var profile = GetArg(args, "--profile") ?? "Default";
                var outDir = GetArg(args, "--out-dir") ?? "";
                var modsJsonPath = GetArg(args, "--mods-json");

                var modPaths = new List<string>();
                if (!string.IsNullOrEmpty(modsJsonPath) && File.Exists(modsJsonPath))
                {
                    var serializer = new JavaScriptSerializer();
                    var raw = File.ReadAllText(modsJsonPath);
                    var parsed = serializer.Deserialize<List<string>>(raw);
                    if (parsed != null)
                    {
                        modPaths.AddRange(parsed);
                    }
                }

                return compiler.Compile(new CompileRequest
                {
                    GameDir = gameDir,
                    ProfileName = profile,
                    OutputDir = outDir,
                    ModPaths = modPaths
                });
            }

            NdjsonProtocol.Emit(new NdjsonEvent
            {
                EventType = "error",
                Stage = "args",
                Percent = 100,
                Ok = false,
                Message = "Usage: gw1-frosty-worker.exe --self-test | --compile --game-dir <dir> --profile <name> --mods-json <file> [--out-dir <dir>]",
                Error = "invalid_arguments"
            });
            return 2;
        }

        private static bool HasFlag(string[] args, string flag)
        {
            foreach (var a in args)
            {
                if (string.Equals(a, flag, StringComparison.OrdinalIgnoreCase))
                {
                    return true;
                }
            }
            return false;
        }

        private static string? GetArg(string[] args, string name)
        {
            for (var i = 0; i < args.Length - 1; i++)
            {
                if (string.Equals(args[i], name, StringComparison.OrdinalIgnoreCase))
                {
                    return args[i + 1];
                }
            }
            return null;
        }
    }
}
