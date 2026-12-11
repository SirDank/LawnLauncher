// LawnLauncher — Headless .NET Framework 4.8 Frosty Worker Sidecar
// Copyright (C) 2026 SirDank and LawnLauncher contributors
// Upstream Attribution: Designed to host FrostyToolsuite (Copyright (C) CadeEvs / FrostyToolsuite
// contributors, GPL-3.0) and the writable GW1 community profile (Twig6943/FrostyToolsuiteGW1Linux /
// crzyecks lineage, GPL-3.0). All upstream GPL-3.0 notices must be preserved intact.
// SPDX-License-Identifier: GPL-3.0-only

using System;
using System.Text;

namespace LawnLauncher.FrostyWorker
{
    public sealed class NdjsonEvent
    {
        public string EventType { get; set; } = "progress";
        public string Stage { get; set; } = "";
        public int Percent { get; set; }
        public string Message { get; set; } = "";
        public bool? Ok { get; set; }
        public string? Error { get; set; }
        public string? WorkerVersion { get; set; }
        public bool? FrostyAssembliesPresent { get; set; }
    }

    public static class NdjsonProtocol
    {
        public const string WorkerVersion = "1.0.0-net48";
        private static readonly object EmitLock = new object();

        public static void Emit(NdjsonEvent ev)
        {
            var sb = new StringBuilder(256);
            sb.Append('{');
            sb.Append("\"event\":\"").Append(Escape(ev.EventType)).Append('"');
            sb.Append(",\"stage\":\"").Append(Escape(ev.Stage)).Append('"');
            sb.Append(",\"percent\":").Append(ev.Percent);
            sb.Append(",\"message\":\"").Append(Escape(ev.Message)).Append('"');
            if (ev.Ok.HasValue)
            {
                sb.Append(",\"ok\":").Append(ev.Ok.Value ? "true" : "false");
            }
            if (!string.IsNullOrEmpty(ev.Error))
            {
                sb.Append(",\"error\":\"").Append(Escape(ev.Error!)).Append('"');
            }
            if (!string.IsNullOrEmpty(ev.WorkerVersion))
            {
                sb.Append(",\"worker_version\":\"").Append(Escape(ev.WorkerVersion!)).Append('"');
            }
            if (ev.FrostyAssembliesPresent.HasValue)
            {
                sb.Append(",\"frosty_assemblies_present\":")
                  .Append(ev.FrostyAssembliesPresent.Value ? "true" : "false");
            }
            sb.Append('}');
            lock (EmitLock)
            {
                Console.Out.WriteLine(sb.ToString());
                Console.Out.Flush();
            }
        }

        private static string Escape(string? input)
        {
            if (input == null || input.Length == 0)
            {
                return "";
            }
            var sb = new StringBuilder(input.Length + 8);
            foreach (var c in input)
            {
                switch (c)
                {
                    case '\\':
                        sb.Append("\\\\");
                        break;
                    case '"':
                        sb.Append("\\\"");
                        break;
                    case '\b':
                        sb.Append("\\b");
                        break;
                    case '\f':
                        sb.Append("\\f");
                        break;
                    case '\r':
                        sb.Append("\\r");
                        break;
                    case '\n':
                        sb.Append("\\n");
                        break;
                    case '\t':
                        sb.Append("\\t");
                        break;
                    default:
                        if (c < 0x20)
                        {
                            sb.Append("\\u").Append(((int)c).ToString("x4"));
                        }
                        else
                        {
                            sb.Append(c);
                        }
                        break;
                }
            }
            return sb.ToString();
        }
    }
}
