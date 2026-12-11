// LawnLauncher — Headless .NET Framework 4.8 Frosty Worker Sidecar
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Upstream Attribution: Wraps FrostyToolsuite (Copyright (C) CadeEvs / FrostyToolsuite
// contributors, GPL-3.0) + writable GW1 community profile (Twig6943/FrostyToolsuiteGW1Linux /
// crzyecks lineage, GPL-3.0). Preserve all upstream GPL-3.0 copyright notices.
// SPDX-License-Identifier: GPL-3.0-only

using System;
using System.Collections;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;

namespace LawnLauncher.FrostyWorker
{
    public sealed class CompileRequest
    {
        public string GameDir { get; set; } = "";
        public string ProfileName { get; set; } = "Default";
        public string OutputDir { get; set; } = "";
        public string CacheDir { get; set; } = "";
        public List<string> ModPaths { get; set; } = new List<string>();
    }

    public sealed class Gw1FrostyCompiler
    {
        private const string Gw1ExeName = "PVZ.Main_Win64_Retail.exe";
        private const string Gw1ProcessName = "PVZ.Main_Win64_Retail";

        private static readonly object ResolverLock = new object();
        private static bool _resolversRegistered;
        private static string _resolverBaseDir = "";

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool SetDllDirectory(string lpPathName);

        private readonly string _workerBaseDir;

        public Gw1FrostyCompiler(string workerBaseDir)
        {
            _workerBaseDir = Path.GetFullPath(workerBaseDir.TrimEnd('\\', '/'));
        }

        public bool HasFrostyAssemblies()
        {
            return File.Exists(Path.Combine(_workerBaseDir, "FrostyCore.dll"))
                && File.Exists(Path.Combine(_workerBaseDir, "FrostySdk.dll"))
                && File.Exists(Path.Combine(_workerBaseDir, "FrostyModSupport.dll"))
                && File.Exists(Path.Combine(_workerBaseDir, "Profiles", "PVZ1SDK.dll"));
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

            if (!IsValidProfileName(req.ProfileName))
            {
                return Fail("preflight", $"Invalid profile name: '{req.ProfileName}'");
            }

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
                    "Upstream FrostyToolsuiteGW1Linux assemblies (FrostyCore.dll, FrostySdk.dll, FrostyModSupport.dll, Profiles/PVZ1SDK.dll) " +
                    "were not found beside gw1-frosty-worker.exe."
                );
            }

            var patchDataDir = Path.Combine(targetModData, "Update", "Patch", "Data");
            Directory.CreateDirectory(patchDataDir);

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
            var running = Process.GetProcessesByName(Gw1ProcessName);
            try
            {
                foreach (var proc in running)
                {
                    var isLive = false;
                    try
                    {
                        isLive = !proc.HasExited;
                    }
                    catch
                    {
                        isLive = true;
                    }
                    if (isLive)
                    {
                        return Fail(
                            "preflight",
                            $"{Gw1ExeName} is already running (PID {proc.Id}). Close the game before rebuilding ModData."
                        );
                    }
                }
            }
            finally
            {
                foreach (var proc in running)
                {
                    proc.Dispose();
                }
            }

            var prevCwd = Environment.CurrentDirectory;
            var prevSyncCtx = SynchronizationContext.Current;
            var cacheWorkDir = ResolvePortableCacheDir(req.CacheDir);

            try
            {
                NdjsonProtocol.Emit(new NdjsonEvent
                {
                    EventType = "progress",
                    Stage = "load_sdk",
                    Percent = 15,
                    Message = "Loading FrostySdk + writable PVZ.Main_Win64_Retail profile..."
                });

                EnsureResolversRegistered(_workerBaseDir);

                var sdkAsm = Assembly.LoadFrom(Path.Combine(_workerBaseDir, "FrostySdk.dll"));
                var coreAsm = Assembly.LoadFrom(Path.Combine(_workerBaseDir, "FrostyCore.dll"));
                var modSupportAsm = Assembly.LoadFrom(Path.Combine(_workerBaseDir, "FrostyModSupport.dll"));

                var executorType = modSupportAsm.GetType("Frosty.ModSupport.FrostyModExecutor")
                    ?? coreAsm.GetType("Frosty.ModSupport.FrostyModExecutor");
                if (executorType == null)
                {
                    return Fail("load_sdk", "Frosty assemblies do not expose Frosty.ModSupport.FrostyModExecutor.");
                }

                // Run startup initialization with CWD = _workerBaseDir so TypeLibrary/PluginManager locate Profiles/PVZ1SDK.dll cleanly.
                Environment.CurrentDirectory = _workerBaseDir;

                var appType = coreAsm.GetType("Frosty.Core.App");
                var frostyLoggerType = coreAsm.GetType("FrostyCore.FrostyLogger");
                var loggerInstance = frostyLoggerType != null ? Activator.CreateInstance(frostyLoggerType) : null;
                appType?.GetField("Logger", BindingFlags.Public | BindingFlags.Static)?.SetValue(null, loggerInstance);

                InitializeInMemoryConfig(coreAsm);

                // Initialize PluginManager (loads optional Plugins/ if present, otherwise initializes cleanly with 0 plugin profiles).
                IEnumerable? pluginProfiles = null;
                var pluginManagerType = coreAsm.GetType("Frosty.Core.PluginManager");
                var pluginManagerTypeEnum = coreAsm.GetType("Frosty.Core.PluginManagerType");
                if (pluginManagerType != null && pluginManagerTypeEnum != null && loggerInstance != null)
                {
                    var modMgrMode = Enum.Parse(pluginManagerTypeEnum, "ModManager");
                    var pm = Activator.CreateInstance(pluginManagerType, new[] { loggerInstance, modMgrMode });
                    appType?.GetField("PluginManager", BindingFlags.Public | BindingFlags.Static)?.SetValue(null, pm);
                    pluginProfiles = pluginManagerType.GetProperty("Profiles", BindingFlags.Public | BindingFlags.Instance)?.GetValue(pm) as IEnumerable;
                }

                // Initialize ProfilesLibrary strictly in order:
                // 1) ProfilesLibrary.Initialize(IEnumerable<Profile>)
                // 2) ProfilesLibrary.Initialize("PVZ.Main_Win64_Retail")
                // 3) ProfilesLibrary.EnableExecution = true
                var profilesLibType = sdkAsm.GetType("FrostySdk.ProfilesLibrary");
                if (profilesLibType == null)
                {
                    return Fail("load_sdk", "FrostySdk.dll does not expose FrostySdk.ProfilesLibrary.");
                }

                var profileType = sdkAsm.GetType("FrostySdk.Profile");
                var initProfilesMethod = FindEnumerableProfileInitializer(profilesLibType, profileType);
                if (initProfilesMethod != null && profileType != null)
                {
                    var typedProfiles = pluginProfiles ?? Array.CreateInstance(profileType, 0);
                    initProfilesMethod.Invoke(null, new object[] { typedProfiles });
                }

                var selectMethod = profilesLibType.GetMethod("Initialize", new[] { typeof(string) });
                var selected = selectMethod?.Invoke(null, new object[] { Gw1ProcessName });
                if (!(selected is bool ok) || !ok)
                {
                    return Fail("load_sdk", $"FrostySdk.ProfilesLibrary does not recognize profile '{Gw1ProcessName}'.");
                }

                var enableExecField = profilesLibType.GetField("EnableExecution", BindingFlags.Public | BindingFlags.Static);
                enableExecField?.SetValue(null, true);

                // Initialize TypeLibrary while CWD contains Profiles/PVZ1SDK.dll -> maps "EbxClasses" via AssemblyResolve.
                var typeLibType = sdkAsm.GetType("FrostySdk.TypeLibrary");
                var tlInit = typeLibType?.GetMethod("Initialize", new[] { typeof(bool) });
                tlInit?.Invoke(null, new object[] { true });

                // Initialize Frosty.Core.App.PluginManager post-profile plugins if PluginManager was created.
                var pmObj = appType?.GetField("PluginManager", BindingFlags.Public | BindingFlags.Static)?.GetValue(null);
                pluginManagerType?.GetMethod("Initialize", BindingFlags.Public | BindingFlags.Instance)?.Invoke(pmObj, null);

                // Redirect CWD to portable data\frosty-cache\ before FileSystem.Initialize() so sdk.log,
                // Caches\pvz1.cache, and executor.log stay out of tools\, %LOCALAPPDATA%, and game dir.
                Directory.CreateDirectory(cacheWorkDir);
                Directory.CreateDirectory(Path.Combine(cacheWorkDir, "Caches"));
                Environment.CurrentDirectory = cacheWorkDir;

                NdjsonProtocol.Emit(new NdjsonEvent
                {
                    EventType = "progress",
                    Stage = "index_game",
                    Percent = 25,
                    Message = "Indexing GW1 Frostbite SuperBundles & initfs..."
                });

                var cleanGameDir = req.GameDir.TrimEnd('\\', '/');
                var fsType = sdkAsm.GetType("FrostySdk.FileSystem");
                if (fsType == null)
                {
                    return Fail("load_sdk", "FrostySdk.dll does not expose FrostySdk.FileSystem.");
                }

                var fsInstance = Activator.CreateInstance(fsType, new object[] { cleanGameDir });
                if (fsInstance == null)
                {
                    return Fail("load_sdk", $"Failed to construct FrostySdk.FileSystem for {cleanGameDir}.");
                }

                var addSourceMethod = fsType.GetMethod("AddSource", new[] { typeof(string), typeof(bool) });
                var sourcesProp = profilesLibType.GetProperty("Sources", BindingFlags.Public | BindingFlags.Static)?.GetValue(null) as IEnumerable;
                if (addSourceMethod != null && sourcesProp != null)
                {
                    foreach (var src in sourcesProp)
                    {
                        var srcType = src.GetType();
                        var srcPath = srcType.GetField("Path")?.GetValue(src) as string
                            ?? srcType.GetProperty("Path")?.GetValue(src) as string;
                        var subDirsObj = srcType.GetField("SubDirs")?.GetValue(src)
                            ?? srcType.GetProperty("SubDirs")?.GetValue(src);
                        var subDirs = subDirsObj is bool b && b;
                        if (srcPath != null && srcPath.Length > 0)
                        {
                            addSourceMethod.Invoke(fsInstance, new object[] { srcPath, subDirs });
                        }
                    }
                }

                var fsInitMethod = fsType.GetMethod("Initialize", new[] { typeof(byte[]) });
                fsInitMethod?.Invoke(fsInstance, new object?[] { null });

                // .NET Framework 4.8 Directory.Delete(path, true) throws UnauthorizedAccessException on NTFS Directory Junctions.
                // Safely unlink any pre-existing NTFS reparse points under targetModData before FrostyModExecutor runs.
                if (UnlinkReparsePointsSafely(targetModData))
                {
                    var modsJson = Path.Combine(targetModData, "Update", "Patch", "Data", "mods.json");
                    if (File.Exists(modsJson))
                    {
                        File.Delete(modsJson);
                    }
                }

                var installMethod = executorType.GetMethod("Install", BindingFlags.Public | BindingFlags.Instance);
                if (installMethod == null)
                {
                    return Fail("compile", "FrostyModExecutor does not expose headless Install(...) method.");
                }

                SynchronizationContext.SetSynchronizationContext(new InlineSynchronizationContext());
                var taskLogger = CreateHeadlessTaskLogger(coreAsm);

                var instance = Activator.CreateInstance(executorType);
                if (instance == null)
                {
                    return Fail("compile", "Failed to instantiate FrostyModExecutor.");
                }

                NdjsonProtocol.Emit(new NdjsonEvent
                {
                    EventType = "progress",
                    Stage = "compile",
                    Percent = 35,
                    Message = $"Compiling {req.ModPaths.Count} .fbmod archive(s) via FrostyModExecutor.Install into {targetModData}..."
                });

                var parameters = installMethod.GetParameters();
                if (parameters.Length < 6)
                {
                    return Fail("compile", $"Unsupported FrostyModExecutor.Install signature ({parameters.Length} params).");
                }

                var args = new object?[parameters.Length];
                args[0] = fsInstance;
                args[1] = CancellationToken.None;
                args[2] = taskLogger;
                args[3] = cleanGameDir + "\\";
                args[4] = req.ProfileName;
                args[5] = req.ModPaths.ToArray();
                for (var i = 6; i < parameters.Length; i++)
                {
                    args[i] = parameters[i].HasDefaultValue ? parameters[i].DefaultValue : null;
                }

                var resultObj = installMethod.Invoke(instance, args);
                if (resultObj is int exitCode && exitCode != 0)
                {
                    var detail = ReadExecutorLogTail(cacheWorkDir);
                    var suffix = string.IsNullOrEmpty(detail) ? "" : $": {detail}";
                    return Fail("compile", $"FrostyModExecutor.Install returned status {exitCode}{suffix}");
                }

                var modsJsonOut = Path.Combine(targetModData, "Update", "Patch", "Data", "mods.json");
                if (!File.Exists(modsJsonOut))
                {
                    return Fail("compile", $"FrostyModExecutor.Install exited 0 but did not produce {modsJsonOut}.");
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
                var detail = ReadExecutorLogTail(cacheWorkDir);
                var msg = tie.InnerException.Message;
                if (!string.IsNullOrEmpty(detail))
                {
                    msg = $"{detail} ({msg})";
                }
                return Fail("compile", $"FrostyModExecutor exception: {msg}");
            }
            catch (Exception ex)
            {
                var detail = ReadExecutorLogTail(cacheWorkDir);
                var msg = string.IsNullOrEmpty(detail) ? ex.Message : $"{detail} ({ex.Message})";
                return Fail("compile", $"Frosty worker exception: {msg}");
            }
            finally
            {
                SynchronizationContext.SetSynchronizationContext(prevSyncCtx);
                try
                {
                    Environment.CurrentDirectory = prevCwd;
                }
                catch
                {
                }
            }
        }

        private static void EnsureResolversRegistered(string workerBaseDir)
        {
            lock (ResolverLock)
            {
                if (_resolversRegistered)
                {
                    return;
                }

                _resolverBaseDir = workerBaseDir;
                var thirdPartyDir = Path.Combine(workerBaseDir, "ThirdParty");
                if (Directory.Exists(thirdPartyDir))
                {
                    SetDllDirectory(thirdPartyDir);
                }

                AppDomain.CurrentDomain.AssemblyResolve += OnAssemblyResolve;
                _resolversRegistered = true;
            }
        }

        private static Assembly? OnAssemblyResolve(object sender, ResolveEventArgs args)
        {
            var simpleName = new AssemblyName(args.Name).Name;
            if (string.IsNullOrEmpty(simpleName))
            {
                return null;
            }

            if (string.Equals(simpleName, "EbxClasses", StringComparison.OrdinalIgnoreCase))
            {
                var sdkPath = Path.Combine(_resolverBaseDir, "Profiles", "PVZ1SDK.dll");
                return File.Exists(sdkPath) ? Assembly.LoadFrom(sdkPath) : null;
            }

            var fileName = simpleName + ".dll";
            string[] probeDirs =
            {
                _resolverBaseDir,
                Path.Combine(_resolverBaseDir, "ThirdParty"),
                Path.Combine(_resolverBaseDir, "Profiles"),
                Path.Combine(_resolverBaseDir, "Plugins")
            };

            foreach (var dir in probeDirs)
            {
                var candidate = Path.Combine(dir, fileName);
                if (File.Exists(candidate))
                {
                    return Assembly.LoadFrom(candidate);
                }
            }
            return null;
        }

        private static void InitializeInMemoryConfig(Assembly coreAsm)
        {
            var configType = coreAsm.GetType("Frosty.Core.Config");
            if (configType == null)
            {
                return;
            }

            var cfg = Activator.CreateInstance(configType);
            if (cfg == null)
            {
                return;
            }

            var currentProp = configType.GetProperty("Current", BindingFlags.Public | BindingFlags.Static);
            currentProp?.GetSetMethod(true)?.Invoke(null, new[] { cfg });

            // Populate in-memory GlobalOptions directly so Config.Save() never writes to %LOCALAPPDATA%\Frosty.
            var globalOpts = configType.GetProperty("GlobalOptions", BindingFlags.Public | BindingFlags.Instance)?.GetValue(cfg) as IDictionary;
            if (globalOpts != null)
            {
                globalOpts["UseHardLink"] = true;
                globalOpts["MaxCasFileSize"] = "1GB";
            }
        }

        private static MethodInfo? FindEnumerableProfileInitializer(Type profilesLibType, Type? profileType)
        {
            if (profileType == null)
            {
                return null;
            }
            foreach (var m in profilesLibType.GetMethods(BindingFlags.Public | BindingFlags.Static))
            {
                if (m.Name != "Initialize")
                {
                    continue;
                }
                var ps = m.GetParameters();
                if (ps.Length == 1 && ps[0].ParameterType != typeof(string))
                {
                    return m;
                }
            }
            return null;
        }

        private static object CreateHeadlessTaskLogger(Assembly coreAsm)
        {
            var twType = coreAsm.GetType("Frosty.Core.Windows.FrostyTaskWindow")
                ?? throw new InvalidOperationException("Missing Frosty.Core.Windows.FrostyTaskWindow");
            var tlType = coreAsm.GetType("Frosty.Core.FrostyTaskLogger")
                ?? throw new InvalidOperationException("Missing Frosty.Core.FrostyTaskLogger");

            var taskWindow = FormatterServices.GetUninitializedObject(twType);
            if (taskWindow is INotifyPropertyChanged npc)
            {
                var statusProp = twType.GetProperty("Status");
                var progressProp = twType.GetProperty("Progress");
                var lastMsg = "";
                var lastPct = -1;
                var emitGate = new object();

                npc.PropertyChanged += (sender, evt) =>
                {
                    var rawStatus = (statusProp?.GetValue(taskWindow) as string ?? "").Trim();
                    var rawProgress = progressProp?.GetValue(taskWindow);
                    var pctDouble = rawProgress is double d ? d : 0.0;
                    var mappedPct = (int)Math.Max(35, Math.Min(98, Math.Round(35.0 + pctDouble * 0.63)));
                    var isNumericOnly = rawStatus.Length == 0
                        || double.TryParse(rawStatus, NumberStyles.Float, CultureInfo.InvariantCulture, out double _);

                    lock (emitGate)
                    {
                        if (isNumericOnly)
                        {
                            if (Math.Abs(mappedPct - lastPct) < 3)
                            {
                                return;
                            }
                            lastPct = mappedPct;
                            var stagePrefix = lastMsg.Length > 0 ? lastMsg : "Compiling ModData";
                            NdjsonProtocol.Emit(new NdjsonEvent
                            {
                                EventType = "progress",
                                Stage = "compile",
                                Percent = mappedPct,
                                Message = $"{stagePrefix} ({pctDouble:0}%)"
                            });
                            return;
                        }

                        if (rawStatus == lastMsg)
                        {
                            return;
                        }

                        lastMsg = rawStatus;
                        lastPct = mappedPct;
                        NdjsonProtocol.Emit(new NdjsonEvent
                        {
                            EventType = "progress",
                            Stage = "compile",
                            Percent = mappedPct,
                            Message = rawStatus
                        });
                    }
                };
            }

            return Activator.CreateInstance(tlType, new[] { taskWindow })
                ?? throw new InvalidOperationException("Failed to construct FrostyTaskLogger");
        }

        private string ResolvePortableCacheDir(string explicitCacheDir)
        {
            if (!string.IsNullOrWhiteSpace(explicitCacheDir))
            {
                return Path.GetFullPath(explicitCacheDir);
            }

            var parentDir = Directory.GetParent(_workerBaseDir)?.FullName;
            if (!string.IsNullOrEmpty(parentDir))
            {
                var portableData = Path.Combine(parentDir, "data");
                if (Directory.Exists(portableData))
                {
                    return Path.Combine(portableData, "frosty-cache");
                }
            }

            return Path.Combine(_workerBaseDir, "frosty-cache");
        }

        private static bool UnlinkReparsePointsSafely(string rootDir)
        {
            if (!Directory.Exists(rootDir))
            {
                return false;
            }

            var unlinkedAny = false;
            try
            {
                if ((File.GetAttributes(rootDir) & FileAttributes.ReparsePoint) != 0)
                {
                    Directory.Delete(rootDir, false);
                    return true;
                }

                foreach (var sub in Directory.GetDirectories(rootDir))
                {
                    if (UnlinkReparsePointsSafely(sub))
                    {
                        unlinkedAny = true;
                    }
                }
            }
            catch
            {
            }
            return unlinkedAny;
        }

        private static bool IsValidProfileName(string? name)
        {
            if (name == null || name.Length == 0 || name.Length > 64)
            {
                return false;
            }
            foreach (var c in name)
            {
                var ok = (c >= 'a' && c <= 'z')
                    || (c >= 'A' && c <= 'Z')
                    || (c >= '0' && c <= '9')
                    || c == '-'
                    || c == '_';
                if (!ok)
                {
                    return false;
                }
            }
            return true;
        }

        private static string ReadExecutorLogTail(string cacheWorkDir)
        {
            var logPath = Path.Combine(cacheWorkDir, "executor.log");
            if (!File.Exists(logPath))
            {
                return "";
            }
            try
            {
                const int maxTailBytes = 32 * 1024;
                string tailText;
                using (var fs = new FileStream(logPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                {
                    var length = fs.Length;
                    if (length == 0)
                    {
                        return "";
                    }
                    var toRead = (int)Math.Min(length, maxTailBytes);
                    fs.Seek(-toRead, SeekOrigin.End);
                    var buffer = new byte[toRead];
                    var totalRead = 0;
                    while (totalRead < toRead)
                    {
                        var read = fs.Read(buffer, totalRead, toRead - totalRead);
                        if (read <= 0)
                        {
                            break;
                        }
                        totalRead += read;
                    }
                    tailText = Encoding.UTF8.GetString(buffer, 0, totalRead);
                }

                var lines = tailText.Split(new[] { "\r\n", "\n" }, StringSplitOptions.RemoveEmptyEntries);
                for (var i = lines.Length - 1; i >= 0; i--)
                {
                    var line = lines[i].Trim();
                    if (line.Contains("Details:") || line.Contains("Exception"))
                    {
                        return line;
                    }
                }
                return lines.Length > 0 ? lines[lines.Length - 1].Trim() : "";
            }
            catch
            {
                return "";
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

        private sealed class InlineSynchronizationContext : SynchronizationContext
        {
            public override void Post(SendOrPostCallback d, object state)
            {
                d(state);
            }
        }
    }
}
