using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

class Game { public long Id; public string Name; public override string ToString() { return Name + "  [" + Id + "]"; } }
class Run { public Game G; public Process P; public DateTime Start = DateTime.Now;
    public override string ToString() { var t = DateTime.Now - Start; return string.Format("{0}:{1:00}:{2:00}  {3}", (int)t.TotalHours, t.Minutes, t.Seconds, G.Name); } }

class App : Form
{
    ListBox all = new ListBox(), run = new ListBox();
    TextBox search = new TextBox();
    NumericUpDown limit = new NumericUpDown();
    Label status = new Label();
    List<Game> games = new List<Game>();

    [STAThread]
    static void Main(string[] a)
    {
        if (a.Length == 3 && a[0] == "--idle") { Idle(long.Parse(a[1]), int.Parse(a[2])); return; }
        Application.EnableVisualStyles();
        Application.Run(new App());
    }

    // one hidden process per game; exits when the window process is gone
    static void Idle(long id, int parent)
    {
        try {
            using (var c = new SAM.API.Client()) {
                c.Initialize(id);
                var p = Process.GetProcessById(parent);
                while (!p.HasExited) Thread.Sleep(1000);
            }
        } catch { Environment.Exit(1); }
    }

    static IEnumerable<Game> Installed()
    {
        var root = Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam", "SteamPath", null) as string;
        if (root == null) yield break;
        var libs = new List<string> { root };
        var vdf = Path.Combine(root, "steamapps", "libraryfolders.vdf");
        if (File.Exists(vdf))
            foreach (Match m in Regex.Matches(File.ReadAllText(vdf), "\"path\"\\s+\"([^\"]+)\""))
                libs.Add(m.Groups[1].Value.Replace(@"\\", @"\"));
        foreach (var lib in libs) {
            var dir = Path.Combine(lib, "steamapps");
            if (!Directory.Exists(dir)) continue;
            foreach (var f in Directory.GetFiles(dir, "appmanifest_*.acf")) {
                var t = File.ReadAllText(f, Encoding.UTF8);
                long id;
                if (long.TryParse(Regex.Match(t, "\"appid\"\\s+\"(\\d+)\"").Groups[1].Value, out id) && id != 228980)
                    yield return new Game { Id = id, Name = Regex.Match(t, "\"name\"\\s+\"([^\"]+)\"").Groups[1].Value };
            }
        }
    }

    T Add<T>(T c, int x, int y, int w, int h) where T : Control { c.SetBounds(x, y, w, h); Controls.Add(c); return c; }
    void Btn(string text, int x, int y, int w, Action act) { var b = Add(new Button { Text = text }, x, y, w, 28); b.Click += (s, e) => act(); }

    App()
    {
        Text = "Накрутка часов"; ClientSize = new Size(640, 430); Font = new Font("Segoe UI", 9);
        FormBorderStyle = FormBorderStyle.FixedSingle; MaximizeBox = false; StartPosition = FormStartPosition.CenterScreen;
        Add(new Label { Text = "Все игры (поиск или ID):" }, 10, 8, 300, 20);
        Add(new Label { Text = "Запущенные:" }, 330, 8, 300, 20);
        Add(search, 10, 30, 300, 24);
        Add(all, 10, 60, 300, 290); Add(run, 330, 30, 300, 320);
        all.SelectionMode = run.SelectionMode = SelectionMode.MultiExtended;
        all.HorizontalScrollbar = run.HorizontalScrollbar = true;
        Btn("Запустить →", 10, 355, 300, StartSelected);
        Btn("Стоп", 330, 355, 145, () => Stop(run.SelectedItems.Cast<Run>().ToList()));
        Btn("Стоп все", 485, 355, 145, () => Stop(run.Items.Cast<Run>().ToList()));
        Add(new Label { Text = "Автостоп через часов (0 = нет):" }, 10, 395, 205, 20);
        limit.Maximum = 1000; Add(limit, 220, 392, 90, 24);
        Add(status, 330, 395, 300, 30);

        games = Installed().GroupBy(g => g.Id).Select(g => g.First()).OrderBy(g => g.Name).ToList();
        search.TextChanged += (s, e) => Filter();
        all.DoubleClick += (s, e) => StartSelected();
        Filter();
        var timer = new System.Windows.Forms.Timer { Interval = 1000, Enabled = true };
        timer.Tick += (s, e) => Tick();
        FormClosing += (s, e) => Stop(run.Items.Cast<Run>().ToList());
    }

    void Filter()
    {
        all.Items.Clear();
        var q = search.Text.Trim();
        foreach (var g in games)
            if (g.ToString().IndexOf(q, StringComparison.CurrentCultureIgnoreCase) >= 0) all.Items.Add(g);
        long id;
        if (long.TryParse(q, out id) && id > 0 && !games.Any(g => g.Id == id))
            all.Items.Add(new Game { Id = id, Name = "Игра по ID" });
    }

    void StartSelected()
    {
        foreach (var g in all.SelectedItems.Cast<Game>().ToList()) {
            if (run.Items.Cast<Run>().Any(r => r.G.Id == g.Id)) continue;
            if (run.Items.Count >= 32) { status.Text = "Максимум 32 игры"; break; }
            var p = Process.Start(new ProcessStartInfo(Application.ExecutablePath, "--idle " + g.Id + " " + Process.GetCurrentProcess().Id) { UseShellExecute = false });
            run.Items.Add(new Run { G = g, P = p });
        }
    }

    void Stop(List<Run> list)
    {
        foreach (var r in list) { try { if (!r.P.HasExited) r.P.Kill(); } catch { } run.Items.Remove(r); }
    }

    void Tick()
    {
        for (int i = run.Items.Count - 1; i >= 0; i--) {
            var r = (Run)run.Items[i];
            if (r.P.HasExited) { status.Text = "Не запустилась: " + r.G.Name + " (Steam открыт?)"; run.Items.RemoveAt(i); }
            else if (limit.Value > 0 && (DateTime.Now - r.Start).TotalHours >= (double)limit.Value) Stop(new List<Run> { r });
            else { bool sel = run.GetSelected(i); run.Items[i] = r; run.SetSelected(i, sel); }
        }
    }
}
