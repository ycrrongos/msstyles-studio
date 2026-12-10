// 从 msstyleEditor 的 libmsstyle 源文件导出数据表（只读，编译时直接把源文件编进来）。
// 用法：ExportTables.exe <classes.txt> <out.json>
// 许可：libmsstyle 为 MIT（nptr/msstyleEditor），本文件仅做反射导出，不改其逻辑。
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text;
using libmsstyle;

internal static class ExportTables
{
    private static readonly StringBuilder Sb = new StringBuilder();

    private static void W(string s) { Sb.Append(s); }

    private static string Esc(string s)
    {
        if (s == null) return string.Empty;
        var b = new StringBuilder(s.Length + 8);
        foreach (char c in s)
        {
            switch (c)
            {
                case '"': b.Append("\\\""); break;
                case '\\': b.Append("\\\\"); break;
                case '\n': b.Append("\\n"); break;
                case '\r': b.Append("\\r"); break;
                case '\t': b.Append("\\t"); break;
                default:
                    if (c < 0x20) b.Append("\\u" + ((int)c).ToString("x4", CultureInfo.InvariantCulture));
                    else b.Append(c);
                    break;
            }
        }
        return b.ToString();
    }

    private static string Q(string s) { return "\"" + Esc(s) + "\""; }

    private static void Obj(params string[] parts) { W("{"); W(string.Join(",", parts)); W("}"); }

    private static string Entries(IEnumerable<VisualStyleStateEntry> list)
    {
        return "[" + string.Join(",", list.Select(e => "{" + Q("value") + ":" + e.Value + "," + Q("name") + ":" + Q(e.Name) + "}")) + "]";
    }

    private static string EnumEntries(IEnumerable<VisualStyleEnumEntry> list)
    {
        return "[" + string.Join(",", list.Select(e => "{" + Q("value") + ":" + e.Value + "," + Q("name") + ":" + Q(e.Name) + "}")) + "]";
    }

    private static int Main(string[] args)
    {
        string classesFile = args.Length > 0 ? args[0] : null;
        string outFile = args.Length > 1 ? args[1] : "tables.json";

        var stateFields = typeof(VisualStyleStates)
            .GetFields(BindingFlags.Public | BindingFlags.Static)
            .Where(f => f.FieldType == typeof(List<VisualStyleStateEntry>))
            .ToArray();
        var stateNames = new Dictionary<object, string>();
        foreach (var f in stateFields) stateNames[f.GetValue(null)] = f.Name;

        var partFields = typeof(VisualStyleParts)
            .GetFields(BindingFlags.Public | BindingFlags.Static)
            .Where(f => f.FieldType == typeof(List<VisualStylePartEntry>))
            .ToArray();
        var partNames = new Dictionary<object, string>();
        foreach (var f in partFields) partNames[f.GetValue(null)] = f.Name;

        var enumFields = typeof(VisualStyleEnums)
            .GetFields(BindingFlags.Public | BindingFlags.Static)
            .Where(f => f.FieldType == typeof(List<VisualStyleEnumEntry>))
            .ToArray();
        var enumNames = new Dictionary<object, string>();
        foreach (var f in enumFields) enumNames[f.GetValue(null)] = f.Name;

        W("{\n");

        // meta
        W(Q("meta") + ":{");
        W(Q("source") + ":" + Q("nptr/msstyleEditor libmsstyle (MIT)") + ",");
        W(Q("generatedBy") + ":" + Q("tools/export-tables/ExportTables.cs") + ",");
        W(Q("generatedAtUtc") + ":" + Q(DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ", CultureInfo.InvariantCulture)));
        W("},\n");

        // platforms
        W(Q("platforms") + ":[" + string.Join(",", Enum.GetNames(typeof(Platform)).Select(Q)) + "],\n");

        // identifiers
        var ids = Enum.GetValues(typeof(IDENTIFIER)).Cast<object>()
            .Select(v => new { Name = Enum.GetName(typeof(IDENTIFIER), v), Value = Convert.ToInt32(v, CultureInfo.InvariantCulture) })
            .OrderBy(x => x.Value).ThenBy(x => x.Name, StringComparer.Ordinal)
            .ToArray();
        W(Q("identifiers") + ":[" + string.Join(",", ids.Select(i => "{" + Q("name") + ":" + Q(i.Name) + "," + Q("value") + ":" + i.Value + "}")) + "],\n");

        // properties
        var props = VisualStyleProperties.PROPERTY_INFO_MAP
            .OrderBy(kv => kv.Key)
            .Select(kv => "{" + Q("id") + ":" + kv.Key + "," + Q("name") + ":" + Q(kv.Value.Name) + "," + Q("typeId") + ":" + kv.Value.TypeId + "," + Q("description") + ":" + Q(kv.Value.Description) + "}");
        W(Q("properties") + ":[" + string.Join(",", props) + "],\n");

        // property -> enum list
        var propEnum = new List<string>();
        var propIds = new HashSet<int>(VisualStyleProperties.PROPERTY_INFO_MAP.Keys);
        foreach (var i in ids) propIds.Add(i.Value);
        foreach (var pid in propIds.OrderBy(x => x))
        {
            List<VisualStyleEnumEntry> list = null;
            try { list = VisualStyleEnums.Find(pid); } catch { list = null; }
            if (list == null) continue;
            string name;
            if (!enumNames.TryGetValue(list, out name)) name = null;
            propEnum.Add("{" + Q("propertyId") + ":" + pid + "," + Q("enumList") + ":" + (name == null ? "null" : Q(name)) + "}");
        }
        W(Q("propertyEnums") + ":[" + string.Join(",", propEnum) + "],\n");

        // enums
        W(Q("enums") + ":{");
        W(string.Join(",", enumFields.Select(f => Q(f.Name) + ":" + EnumEntries((List<VisualStyleEnumEntry>)f.GetValue(null)))));
        W("},\n");

        // states
        W(Q("states") + ":{");
        W(string.Join(",", stateFields.Select(f => Q(f.Name) + ":" + Entries((List<VisualStyleStateEntry>)f.GetValue(null)))));
        W("},\n");

        // parts
        W(Q("parts") + ":{");
        W(string.Join(",", partFields.Select(f =>
        {
            var list = (List<VisualStylePartEntry>)f.GetValue(null);
            var items = list.Select(p =>
            {
                string sname;
                string states;
                if (p.States != null && stateNames.TryGetValue(p.States, out sname)) states = Q(sname);
                else states = p.States == null ? "null" : Entries(p.States);
                return "{" + Q("id") + ":" + p.Id + "," + Q("name") + ":" + Q(p.Name) + "," + Q("states") + ":" + states + "}";
            });
            return Q(f.Name) + ":[" + string.Join(",", items) + "]";
        })));
        W("},\n");

        // timing functions + animations
        W(Q("timingFunctions") + ":[" + string.Join(",",
            VisualStyleAnimations.TimingFunctionNameMap.OrderBy(kv => kv.Key)
                .Select(kv => "{" + Q("id") + ":" + kv.Key + "," + Q("name") + ":" + Q(kv.Value) + "}")) + "],\n");

        W(Q("animations") + ":[" + string.Join(",",
            VisualStyleAnimations.AnimationNameMap.OrderBy(kv => kv.Key)
                .Select(kv => "{" + Q("id") + ":" + kv.Key + "," + Q("name") + ":" + Q(kv.Value.AnimationName) + "," + Q("states") + ":[" +
                    string.Join(",", kv.Value.AnimationStateDict.OrderBy(s => s.Key)
                        .Select(s => "{" + Q("id") + ":" + s.Key + "," + Q("name") + ":" + Q(s.Value) + "}")) + "]}")) + "]");

        // class -> parts（用真实主题里的类名调用 msstyleEditor 的 Find，避免手抄它的匹配链）
        if (!string.IsNullOrEmpty(classesFile) && File.Exists(classesFile))
        {
            var classes = File.ReadAllLines(classesFile)
                .Select(l => l.Trim())
                .Where(l => l.Length > 0 && !l.StartsWith("#"))
                .Distinct(StringComparer.Ordinal)
                .OrderBy(l => l, StringComparer.Ordinal)
                .ToArray();
            var platforms = Enum.GetValues(typeof(Platform)).Cast<Platform>().ToArray();
            var rows = new List<string>();
            int unresolved = 0;
            foreach (var cls in classes)
            {
                foreach (var pf in platforms)
                {
                    List<VisualStylePartEntry> parts = null;
                    string err = null;
                    try { parts = VisualStyleParts.Find(cls, pf); }
                    catch (Exception ex) { err = ex.GetType().Name + ": " + ex.Message; }
                    string listName = null;
                    if (parts != null && parts.Count > 0)
                    {
                        if (!partNames.TryGetValue(parts, out listName)) listName = null;
                    }
                    if (listName == null) unresolved++;
                    rows.Add("{" + Q("class") + ":" + Q(cls) + "," + Q("platform") + ":" + Q(pf.ToString()) + "," +
                             Q("parts") + ":" + (listName == null ? "null" : Q(listName)) +
                             (err == null ? string.Empty : "," + Q("error") + ":" + Q(err)) + "}");
                }
            }
            W(",\n" + Q("classParts") + ":[" + string.Join(",", rows) + "]");
            W(",\n" + Q("classPartsSummary") + ":{" + Q("classes") + ":" + classes.Length + "," + Q("rows") + ":" + rows.Count + "," + Q("unresolved") + ":" + unresolved + "}");
            Console.WriteLine("classes=" + classes.Length + " classParts rows=" + rows.Count + " unresolved=" + unresolved);
        }

        W("\n}\n");

        File.WriteAllText(outFile, Sb.ToString(), new UTF8Encoding(false));
        Console.WriteLine("identifiers=" + ids.Length +
                          " properties=" + VisualStyleProperties.PROPERTY_INFO_MAP.Count +
                          " enumLists=" + enumFields.Length +
                          " stateLists=" + stateFields.Length +
                          " partLists=" + partFields.Length +
                          " propertyEnums=" + propEnum.Count +
                          " timingFunctions=" + VisualStyleAnimations.TimingFunctionNameMap.Count +
                          " animations=" + VisualStyleAnimations.AnimationNameMap.Count);
        Console.WriteLine("wrote " + outFile + " (" + new FileInfo(outFile).Length + " bytes)");
        return 0;
    }
}
