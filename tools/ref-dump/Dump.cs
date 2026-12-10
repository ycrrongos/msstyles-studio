// 参考实现转储器：直接编译 msstyleEditor 的 libmsstyle 源文件，用来给 Rust
// 解析器提供逐属性的事实基准（M1 验收：计数与属性值必须逐项一致）。
//
// 用法：Dump.exe <file.msstyles> [out.tsv]
// 许可：libmsstyle 为 MIT（nptr/msstyleEditor），本文件只是调用方。
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using libmsstyle;

internal static class Dump
{
    private static string Q(string s)
    {
        var b = new StringBuilder();
        foreach (char c in s)
        {
            switch (c)
            {
                case '"': b.Append("\\\""); break;
                case '\\': b.Append("\\\\"); break;
                case '\n': b.Append("\\n"); break;
                case '\r': b.Append("\\r"); break;
                case '\t': b.Append("\\t"); break;
                default: b.Append(c); break;
            }
        }
        return "\"" + b + "\"";
    }

    private static string S(object v)
    {
        switch (v)
        {
            case null: return "";
            case bool b: return b ? "1" : "0";
            case string s: return s;
            case System.Drawing.Color c: return c.R + "," + c.G + "," + c.B;
            case Margins m: return m.Left + "," + m.Right + "," + m.Top + "," + m.Bottom;
            case System.Drawing.Size sz: return sz.Width + "," + sz.Height;
            case List<int> li: return string.Join(",", li);
            case List<System.Drawing.Color> lc:
                return string.Join(",", lc.Select(x => "#" + x.R.ToString("x2") + x.G.ToString("x2") + x.B.ToString("x2")));
            case byte[] bytes: return "bytes:" + bytes.Length;
            default: return Convert.ToString(v, CultureInfo.InvariantCulture);
        }
    }

    private static int Main(string[] args)
    {
        if (args.Length < 1)
        {
            Console.Error.WriteLine("usage: Dump <file.msstyles> [out.tsv]");
            return 2;
        }

        string file = args[0];
        string tsv = args.Length > 1 ? args[1] : null;

        using (var style = new VisualStyle())
        {
            style.Load(file);

            int parts = style.Classes.Sum(c => c.Value.Parts.Count);
            int states = style.Classes.Sum(c => c.Value.Parts.Sum(p => p.Value.States.Count));
            int classesWithParts = style.Classes.Count(c => c.Value.Parts.Count > 0);
            int classesWithProps = style.Classes.Count(c => c.Value.Parts.Any(p => p.Value.States.Any(s => s.Value.Properties.Count > 0)));

            Console.WriteLine(
                "{\"file\":" + Q(Path.GetFullPath(file)) +
                ",\"platform\":\"" + style.Platform + "\"" +
                ",\"classes\":" + style.Classes.Count +
                ",\"classesWithParts\":" + classesWithParts +
                ",\"classesWithProps\":" + classesWithProps +
                ",\"parts\":" + parts +
                ",\"states\":" + states +
                ",\"numProperties\":" + style.NumProperties + "}");

            if (tsv != null)
            {
                var rows = new List<string>(style.NumProperties);
                foreach (var cls in style.Classes.OrderBy(c => c.Value.ClassName, StringComparer.Ordinal))
                {
                    foreach (var part in cls.Value.Parts.OrderBy(p => p.Key))
                    {
                        foreach (var state in part.Value.States.OrderBy(s => s.Key))
                        {
                            foreach (var prop in state.Value.Properties)
                            {
                                rows.Add(string.Join("\t", new[]
                                {
                                    cls.Value.ClassName,
                                    part.Key.ToString(CultureInfo.InvariantCulture),
                                    state.Key.ToString(CultureInfo.InvariantCulture),
                                    prop.Header.nameID.ToString(CultureInfo.InvariantCulture),
                                    prop.Header.typeID.ToString(CultureInfo.InvariantCulture),
                                    prop.Header.shortFlag.ToString(CultureInfo.InvariantCulture),
                                    prop.Header.sizeInBytes.ToString(CultureInfo.InvariantCulture),
                                    S(prop.GetValue()),
                                }));
                            }
                        }
                    }
                }
                rows.Sort(StringComparer.Ordinal);
                File.WriteAllLines(tsv, rows, new UTF8Encoding(false));
                Console.Error.WriteLine("wrote " + tsv + " (" + rows.Count + " rows)");
            }
        }
        return 0;
    }
}
