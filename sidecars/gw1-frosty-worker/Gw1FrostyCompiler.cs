// LawnLauncher — Headless .NET Framework 4.8 Frosty Worker Sidecar
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Upstream Attribution: Wraps FrostyToolsuite (Copyright (C) CadeEvs / FrostyToolsuite
// contributors, GPL-3.0) + writable GW1 community profile (Twig6943/FrostyToolsuiteGW1Linux /
// crzyecks lineage, GPL-3.0). Preserve all upstream GPL-3.0 copyright notices.
// SPDX-License-Identifier: GPL-3.0-only

using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Web.Script.Serialization;

namespace LawnLauncher.FrostyWorker
{
    public sealed class CompileRequest
    {
        public string GameDir { get; set; } = "";
        public string ProfileName { get; set; } = "Default";
        public string OutputDir { get; set; } = "";
        public List<string> ModPaths { get; set; } = new List<string>();
    }

    public sealed class Gw1FrostyCompiler
    {
        private const string Gw1ExeName = "PVZ.Main_Win64_Retail.exe";
        private readonly string _workerBaseDir;

        public Gw1FrostyCompiler(string workerBaseDir)
        {
            _workerBaseDir = workerBaseDir;
        }

        public bool HasFrostyAssemblies()
        {
            return File.Exists(Path.Combine(_workerBaseDir, "FrostyCore.dll"))
                && File.Exists(Path.Combine(_workerBaseDir, "FrostySdk.dll"));
        }

        public int Compile(CompileRequest req)
        {
            NdjsonProtocol.Emit(new NdjsonEvent
            {
                EventType = "progress",
                Stage = "preflight",
                Percent = 5,
                Message = $"Validating GW1 directory and {req.ModPaths.Count} mod file(s)..."
            });

            if (string.IsNullOrWhiteSpace(req.GameDir) || !Directory.Exists(req.GameDir))
            {
                return Fail("preflight", $"GW1 game directory does not exist: {req.GameDir}");
            }

            var gameExe = Path.Combine(req.GameDir, Gw1ExeName);
            if (!File.Exists(gameExe))
            {
                return Fail("preflight", $"Missing {Gw1ExeName} in {req.GameDir}");
            }

            foreach (var modPath in req.ModPaths)
            {
                if (!File.Exists(modPath))
                {
                    return Fail("preflight", $"Mod file not found: {modPath}");
                }
            }

            var targetModData = string.IsNullOrWhiteSpace(req.OutputDir)
                ? Path.Combine(req.GameDir, "ModData", req.ProfileName)
                : req.OutputDir;

            var patchDataDir = Path.Combine(targetModData, "Update", "Patch", "Data");
            Directory.CreateDirectory(patchDataDir);

            if (HasFrostyAssemblies())
            {
                return InvokeUpstreamFrostyModExecutor(req, targetModData);
            }

            // When upstream FrostyCore/FrostySdk assemblies are not yet placed in tools/,
            // fail explicitly for non-empty production builds while emitting a clear setup directive.
            if (req.ModPaths.Count > 0)
            {
                return Fail(
                    "frosty_sdk",
                    "Upstream FrostyToolsuiteGW1Linux assemblies (FrostyCore.dll, FrostySdk.dll, writable GW1 profile) " +
                    "were not found beside gw1-frosty-worker.exe. See sidecars/gw1-frosty-worker/README.md."
                );
            }

            // Zero-mod baseline profile layout initialization succeeds cleanly.
            var manifestOut = Path.Combine(targetModData, "lawnlauncher_profile_state.json");
            var serializer = new JavaScriptSerializer();
            File.WriteAllText(manifestOut, serializer.Serialize(new
            {
                profile = req.ProfileName,
                mod_count = 0,
                worker_version = NdjsonProtocol.WorkerVersion,
                compiled_utc = DateTime.UtcNow.ToString("O")
            }));

            NdjsonProtocol.Emit(new NdjsonEvent
            {
                EventType = "complete",
                Stage = "complete",
                Percent = 100,
                Ok = true,
                Message = $"Prepared clean ModData profile at {targetModData}"
            });
            return 0;
        }

        private int InvokeUpstreamFrostyModExecutor(CompileRequest req, string targetModData)
        {
            try
            {
                NdjsonProtocol.Emit(new NdjsonEvent
                {
                    EventType = "progress",
                    Stage = "load_sdk",
                    Percent = 20,
                    Message = "Loading FrostySdk + writable PVZ.Main_Win64_Retail profile..."
                });

                var frostyCorePath = Path.Combine(_workerBaseDir, "FrostyCore.dll");
                var frostySdkPath = Path.Combine(_workerBaseDir, "FrostySdk.dll");
                var frostyModSupportPath = Path.Combine(_workerBaseDir, "FrostyModSupport.dll");

                var sdkAsm = Assembly.LoadFrom(frostySdkPath);
                var coreAsm = Assembly.LoadFrom(frostyCorePath);
                var modSupportAsm = File.Exists(frostyModSupportPath)
                    ? Assembly.LoadFrom(frostyModSupportPath)
                    : coreAsm;

                // Resolve Frosty.ModSupport.FrostyModExecutor from FrostyModSupport.dll or FrostyCore.dll
                var executorType = modSupportAsm.GetType("Frosty.ModSupport.FrostyModExecutor")
                    ?? coreAsm.GetType("Frosty.ModSupport.FrostyModExecutor");
                if (executorType == null)
                {
                    return Fail("load_sdk", "Frosty assemblies do not expose Frosty.ModSupport.FrostyModExecutor.");
                }

                // Initialize FrostySdk.ProfilesLibrary for PVZ.Main_Win64_Retail before constructing FileSystem.
                // Upstream signature: ProfilesLibrary.Initialize(IEnumerable<Profile> pluginProfiles) followed by
                // ProfilesLibrary.Initialize(string profileKey). Passing List<object> fails runtime type conversion.
                var profilesLibType = sdkAsm.GetType("FrostySdk.ProfilesLibrary");
                if (profilesLibType != null)
                {
                    var profileType = sdkAsm.GetType("FrostySdk.Profile");
                    var initOverloads = profilesLibType.GetMethods(BindingFlags.Public | BindingFlags.Static);
                    foreach (var m in initOverloads)
                    {
                        if (m.Name != "Initialize")
                        {
                            continue;
                        }
                        var ps = m.GetParameters();
                        if (ps.Length == 1 && ps[0].ParameterType != typeof(string) && profileType != null)
                        {
                            var emptyProfiles = Array.CreateInstance(profileType, 0);
                            m.Invoke(null, new object[] { emptyProfiles });
                            break;
                        }
                        if (ps.Length == 0)
                        {
                            m.Invoke(null, null);
                            break;
                        }
                    }

                    var selectMethod = profilesLibType.GetMethod("Initialize", new[] { typeof(string) })
                        ?? profilesLibType.GetMethod("SelectProfile", BindingFlags.Public | BindingFlags.Static);
                    if (selectMethod != null && selectMethod.GetParameters().Length == 1)
                    {
                        selectMethod.Invoke(null, new object[] { "PVZ.Main_Win64_Retail" });
                    }

                    // Ensure writable GW1 profile execution is enabled (FrostyToolsuiteGW1Linux checks EnableExecution)
                    var enableExecProp = profilesLibType.GetProperty("EnableExecution", BindingFlags.Public | BindingFlags.Static);
                    if (enableExecProp != null && enableExecProp.CanWrite)
                    {
                        enableExecProp.SetValue(null, true);
                    }
                    else
                    {
                        var enableExecField = profilesLibType.GetField("EnableExecution", BindingFlags.Public | BindingFlags.Static);
                        enableExecField?.SetValue(null, true);
                    }
                }

                // Construct FrostySdk.FileSystem(gameDir)
                var fsType = sdkAsm.GetType("FrostySdk.FileSystem");
                if (fsType == null)
                {
                    return Fail("load_sdk", "FrostySdk.dll does not expose FrostySdk.FileSystem.");
                }
                var fsInstance = Activator.CreateInstance(fsType, new object[] { req.GameDir });
                if (fsInstance == null)
                {
                    return Fail("load_sdk", $"Failed to construct FrostySdk.FileSystem for {req.GameDir}.");
                }

                // Prefer FrostyToolsuiteGW1Linux's Install(...) which compiles ModData WITHOUT
                // launching PVZ.Main_Win64_Retail.exe; fall back to Run(...) only if Install is absent.
                var installMethod = executorType.GetMethod("Install", BindingFlags.Public | BindingFlags.Instance);
                var runMethod = installMethod ?? executorType.GetMethod("Run", BindingFlags.Public | BindingFlags.Instance);
                if (runMethod == null)
                {
                    return Fail("compile", "FrostyModExecutor exposes neither Install(...) nor Run(...) method.");
                }

                var instance = Activator.CreateInstance(executorType);
                if (instance == null)
                {
                    return Fail("compile", "Failed to instantiate FrostyModExecutor.");
                }

                NdjsonProtocol.Emit(new NdjsonEvent
                {
                    EventType = "progress",
                    Stage = "compile",
                    Percent = 50,
                    Message = $"Compiling {req.ModPaths.Count} .fbmod archive(s) via FrostyModExecutor.{runMethod.Name} into {targetModData}..."
                });

                var parameters = runMethod.GetParameters();
                var isInstall = runMethod.Name == "Install";
                var minParams = isInstall ? 6 : 7;
                if (parameters.Length < minParams)
                {
                    return Fail(
                        "compile",
                        $"Unsupported FrostyModExecutor.{runMethod.Name} overload ({parameters.Length} params). Expected at least {minParams}."
                    );
                }

                var args = new object?[parameters.Length];
                args[0] = fsInstance;
                args[1] = System.Threading.CancellationToken.None;
                args[2] = CreateDefaultLoggerOrNull(parameters[2].ParameterType);
                args[3] = req.GameDir.EndsWith("\\", StringComparison.Ordinal) ? req.GameDir : req.GameDir + "\\";
                args[4] = req.ProfileName;
                if (isInstall)
                {
                    // Install(FileSystem, CancellationToken, FrostyTaskLogger, string rootPath, string modPackName, params string[] modPaths)
                    args[5] = req.ModPaths.ToArray();
                    for (int i = 6; i < parameters.Length; i++)
                    {
                        args[i] = parameters[i].HasDefaultValue ? parameters[i].DefaultValue : null;
                    }
                }
                else
                {
                    // Run(FileSystem, CancellationToken, ILogger, string rootPath, string modPackName, string additionalArgs, params string[] modPaths)
                    args[5] = "";
                    args[6] = req.ModPaths.ToArray();
                    for (int i = 7; i < parameters.Length; i++)
                    {
                        args[i] = parameters[i].HasDefaultValue ? parameters[i].DefaultValue : null;
                    }
                }

                var resultObj = runMethod.Invoke(instance, args);
                if (resultObj is int exitCode && exitCode != 0)
                {
                    return Fail("compile", $"FrostyModExecutor.{runMethod.Name} returned non-zero status code {exitCode}.");
                }

                NdjsonProtocol.Emit(new NdjsonEvent
                {
                    EventType = "complete",
                    Stage = "complete",
                    Percent = 100,
                    Ok = true,
                    Message = $"Frosty ModData compiled cleanly to {targetModData}"
                });
                return 0;
            }
            catch (TargetInvocationException tie) when (tie.InnerException != null)
            {
                return Fail("compile", $"FrostyModExecutor exception: {tie.InnerException.Message}");
            }
            catch (Exception ex)
            {
                return Fail("compile", $"Frosty worker exception: {ex.Message}");
            }
        }

        private static object? CreateDefaultLoggerOrNull(Type loggerParamType)
        {
            if (loggerParamType.IsInterface || loggerParamType.IsAbstract)
            {
                return null;
            }
            var ctor = loggerParamType.GetConstructor(Type.EmptyTypes);
            if (ctor == null)
            {
                return null;
            }
            try
            {
                return ctor.Invoke(null);
            }
            catch
            {
                return null;
            }
        }

        private static int Fail(string stage, string error)
        {
            NdjsonProtocol.Emit(new NdjsonEvent
            {
                EventType = "error",
                Stage = stage,
                Percent = 100,
                Ok = false,
                Message = error,
                Error = error
            });
            return 1;
        }
    }
}
