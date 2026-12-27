using System.Diagnostics;
using System.Drawing;
using System.Windows.Forms;
using System.Runtime.InteropServices;

namespace VictoryControl;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        ApplicationConfiguration.Initialize();
        Application.Run(new MainForm());
    }
}

internal sealed class MainForm : Form
{
    private readonly string root = AppContext.BaseDirectory;
    private readonly TextBox gamePath = new() { ReadOnly = true };
    private readonly TextBox exePath = new() { ReadOnly = true };
    private readonly ComboBox resolution = new() { DropDownStyle = ComboBoxStyle.DropDownList };
    private readonly CheckBox dryRun = new() { Text = "Sadece kontrol et (oyunu başlatma)", Checked = true, AutoSize = true };
    private readonly CheckBox sound = new() { Text = "Oyun sesini açık tut", AutoSize = true };
    private readonly CheckBox shadows = new() { Text = "Güneş gölgelerini koru", AutoSize = true };
    private readonly CheckBox quality = new() { Text = "Görsel kaliteyi koru (FPS düşebilir)", AutoSize = true };
    private readonly CheckBox indexed = new() { Text = "Deneysel Indexed Mesh (A/B testi)", AutoSize = true };
    private readonly Label gameState = new() { AutoSize = true };
    private readonly Label exeState = new() { AutoSize = true };
    private readonly Label sdkState = new() { AutoSize = true };
    private readonly Label ramState = new() { AutoSize = true };
    private readonly Label cpuState = new() { AutoSize = true };
    private readonly System.Windows.Forms.Timer telemetryTimer = new() { Interval = 2000 };
    private readonly Label status = new() { AutoSize = true, ForeColor = Color.FromArgb(94, 220, 170) };
    private readonly Button launch = new() { Text = "OYUNU BAŞLAT", Width = 190, Height = 48 };
    private readonly Button dryCheck = new() { Text = "KONTROL ET", Width = 140, Height = 42 };
    private readonly RichTextBox log = new() { ReadOnly = true, BorderStyle = BorderStyle.None, BackColor = Color.FromArgb(12, 18, 29), ForeColor = Color.FromArgb(190, 205, 220), Dock = DockStyle.Fill, Font = new Font("Consolas", 9.5f) };
    private readonly string launcher;
    private readonly string defaultExe;

    private static readonly Color Bg = Color.FromArgb(10, 15, 25);
    private static readonly Color Panel = Color.FromArgb(19, 28, 42);
    private static readonly Color Accent = Color.FromArgb(28, 205, 157);
    private static readonly Color Muted = Color.FromArgb(139, 157, 178);

    public MainForm()
    {
        Text = "VICTORY CONTROL  |  RX 580 EDITION";
        MinimumSize = new Size(1080, 650);
        Size = new Size(1120, 760);
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Bg;
        ForeColor = Color.White;
        Font = new Font("Segoe UI", 10f);
        launcher = Path.Combine(root, "rx580", "run_rx580.ps1");
        defaultExe = Path.Combine(root, "target", "release", "victory.exe");
        BuildUi();
        exePath.Text = File.Exists(defaultExe) ? defaultExe : "";
        RefreshStatus();
        telemetryTimer.Tick += (_, _) => RefreshTelemetry();
        telemetryTimer.Start();
        AppendLog("Victory Control hazır. Hedef oyun: Grand Theft Auto VI (Old Wolf / game_scarlett_master.exe).");
        AppendLog("Güvenli mod varsayılan olarak açık. Gerçek başlatma için bu kutuyu bilerek kaldır.");
    }

    private static double TotalRamGb() => NativeMemory.TotalRamGb();

    private void BuildUi()
    {
        var shell = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 1, BackColor = Bg };
        shell.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 224));
        shell.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        Controls.Add(shell);

        var side = new Panel { Dock = DockStyle.Fill, BackColor = Color.FromArgb(14, 22, 35), Padding = new Padding(22, 24) };
        shell.Controls.Add(side, 0, 0);
        var brand = new Label { Text = "V I C T O R Y", ForeColor = Accent, Font = new Font("Segoe UI", 17, FontStyle.Bold), AutoSize = true, Location = new Point(18, 28) };
        side.Controls.Add(brand);
        var edition = new Label { Text = "RX 580 CONTROL", ForeColor = Muted, Font = new Font("Segoe UI", 9, FontStyle.Bold), AutoSize = true, Location = new Point(20, 62) };
        side.Controls.Add(edition);
        var sideLine = new Panel { BackColor = Color.FromArgb(38, 55, 73), Height = 1, Width = 175, Location = new Point(18, 100) };
        side.Controls.Add(sideLine);
        var sideInfo = new Label { Text = "PERFORMANS\n\n• 720p FPS profili\n• 1080p kalite profili\n• Bellek koruması\n• Güvenli ön kontrol\n\n\nSİSTEM\n\n• Yönetici izni gerekmez\n• Oyun dosyaları değiştirilmez\n• Ayarlar ayrı başlatıcıdan uygulanır", ForeColor = Muted, Font = new Font("Segoe UI", 9.5f), AutoSize = true, Location = new Point(20, 125) };
        side.Controls.Add(sideInfo);
        var version = new Label { Text = "V1.0  •  WINDOWS X64", ForeColor = Color.FromArgb(86, 105, 126), Font = new Font("Segoe UI", 8, FontStyle.Bold), AutoSize = true, Anchor = AnchorStyles.Left | AnchorStyles.Bottom, Location = new Point(20, 690) };
        side.Controls.Add(version);

        var main = new Panel { Dock = DockStyle.Fill, Padding = new Padding(28, 22, 28, 20), BackColor = Bg, AutoScroll = true };
        shell.Controls.Add(main, 1, 0);
        var heading = new Label { Text = "Oyun kontrol merkezi", Font = new Font("Segoe UI", 23, FontStyle.Bold), AutoSize = true, Location = new Point(28, 20) };
        main.Controls.Add(heading);
        var sub = new Label { Text = "RX 580 için sade, kontrollü ve FPS öncelikli başlatma", ForeColor = Muted, AutoSize = true, Location = new Point(31, 62) };
        main.Controls.Add(sub);

        var statusCard = Card(28, 100, 790, 104);
        main.Controls.Add(statusCard);
        AddStatus(statusCard, "GTA VI", gameState, 16, 18);
        AddStatus(statusCard, "VICTORY MOTORU", exeState, 166, 18);
        AddStatus(statusCard, "AGILITY SDK", sdkState, 326, 18);
        AddStatus(statusCard, "İŞLEMCİ", cpuState, 486, 18);
        AddStatus(statusCard, "RAM", ramState, 646, 18);

        var gameCard = Card(28, 220, 790, 112);
        main.Controls.Add(gameCard);
        AddSectionTitle(gameCard, "1  |  GRAND THEFT AUTO VI  •  OLD WOLF", 16, 12);
        gamePath.SetBounds(18, 48, 590, 32);
        StyleTextBox(gamePath);
        gameCard.Controls.Add(gamePath);
        var browseGame = MakeButton("OYUN KLASÖRÜ", 620, 46, 145, 36, false);
        browseGame.Click += (_, _) => BrowseGame();
        gameCard.Controls.Add(browseGame);
        exePath.SetBounds(18, 82, 590, 24);
        StyleTextBox(exePath);
        gameCard.Controls.Add(exePath);
        var browseExe = MakeButton("EXE SEÇ", 620, 78, 145, 30, false);
        browseExe.Click += (_, _) => BrowseExe();
        gameCard.Controls.Add(browseExe);

        var settingsCard = Card(28, 348, 790, 190);
        main.Controls.Add(settingsCard);
        AddSectionTitle(settingsCard, "2  |  GÖRÜNTÜ VE PERFORMANS", 16, 12);
        var resLabel = new Label { Text = "Çözünürlük profili", ForeColor = Muted, AutoSize = true, Location = new Point(18, 51) };
        settingsCard.Controls.Add(resLabel);
        resolution.Items.AddRange(new object[] { "1280x720  —  FPS öncelikli", "1920x1080  —  Görüntü kalitesi" });
        resolution.SelectedIndex = 0;
        resolution.SetBounds(18, 75, 300, 34);
        resolution.BackColor = Color.FromArgb(29, 42, 59);
        resolution.ForeColor = Color.White;
        settingsCard.Controls.Add(resolution);
        sound.SetBounds(355, 54, 350, 24);
        shadows.SetBounds(355, 84, 350, 24);
        quality.SetBounds(18, 124, 400, 24);
        indexed.SetBounds(355, 124, 390, 24);
        foreach (var c in new[] { sound, shadows, quality, indexed }) { c.ForeColor = Color.Gainsboro; settingsCard.Controls.Add(c); }
        var note = new Label { Text = "Indexed Mesh deneysel bir A/B seçeneğidir; varsayılan olarak kapalıdır.", ForeColor = Color.FromArgb(224, 179, 100), AutoSize = true, Location = new Point(18, 158), Font = new Font("Segoe UI", 8.5f) };
        settingsCard.Controls.Add(note);

        var actionCard = Card(28, 554, 790, 100);
        main.Controls.Add(actionCard);
        dryRun.SetBounds(18, 16, 310, 25);
        dryRun.ForeColor = Color.Gainsboro;
        actionCard.Controls.Add(dryRun);
        status.Location = new Point(175, 57);
        actionCard.Controls.Add(status);
        dryCheck.SetBounds(18, 48, 140, 38);
        StyleButton(dryCheck, false);
        dryCheck.Click += async (_, _) => await StartLauncher(true);
        actionCard.Controls.Add(dryCheck);
        launch.SetBounds(575, 25, 190, 48);
        StyleButton(launch, true);
        launch.Click += async (_, _) => await StartLauncher(false);
        actionCard.Controls.Add(launch);

        var logTitle = new Label { Text = "İŞLEM GÜNLÜĞÜ", ForeColor = Muted, Font = new Font("Segoe UI", 9, FontStyle.Bold), AutoSize = true, Location = new Point(30, 670) };
        main.Controls.Add(logTitle);
        var logPanel = new Panel { BackColor = Panel, Location = new Point(28, 694), Size = new Size(790, 112), Padding = new Padding(10) };
        logPanel.Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right;
        logPanel.Controls.Add(log);
        main.Controls.Add(logPanel);

        var footer = new Label { Text = "Canlı RAM/CPU izleme açık • GPU sıcaklığı, VRAM ve gerçek FPS henüz donanım telemetrisine bağlanmadı.\nBu uygulama mevcut victory.exe için kontrol arayüzüdür.", ForeColor = Color.FromArgb(91, 111, 132), AutoSize = true, Location = new Point(30, 820) };
        main.Controls.Add(footer);
        main.Resize += (_, _) => { logPanel.Width = Math.Max(500, main.ClientSize.Width - 56); };
    }

    private Panel Card(int x, int y, int w, int h) => new() { Location = new Point(x, y), Size = new Size(w, h), BackColor = Panel, BorderStyle = BorderStyle.FixedSingle, Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right };
    private void AddSectionTitle(Control parent, string text, int x, int y) => parent.Controls.Add(new Label { Text = text, ForeColor = Accent, Font = new Font("Segoe UI", 9, FontStyle.Bold), AutoSize = true, Location = new Point(x, y) });
    private void AddStatus(Control parent, string title, Label value, int x, int y)
    {
        parent.Controls.Add(new Label { Text = title, ForeColor = Muted, Font = new Font("Segoe UI", 8, FontStyle.Bold), AutoSize = true, Location = new Point(x, y) });
        value.Text = "Kontrol ediliyor";
        value.ForeColor = Color.White;
        value.Font = new Font("Segoe UI", 10, FontStyle.Bold);
        value.Location = new Point(x, y + 26);
        value.AutoSize = true;
        parent.Controls.Add(value);
    }
    private Button MakeButton(string text, int x, int y, int w, int h, bool primary)
    {
        var b = new Button { Text = text, Location = new Point(x, y), Size = new Size(w, h), FlatStyle = FlatStyle.Flat, BackColor = primary ? Accent : Color.FromArgb(35, 51, 69), ForeColor = primary ? Color.FromArgb(7, 22, 25) : Color.White, Font = new Font("Segoe UI", 8.5f, FontStyle.Bold), Cursor = Cursors.Hand };
        b.FlatAppearance.BorderSize = 0;
        return b;
    }
    private void StyleButton(Button b, bool primary)
    {
        b.FlatStyle = FlatStyle.Flat;
        b.FlatAppearance.BorderSize = 0;
        b.BackColor = primary ? Accent : Color.FromArgb(35, 51, 69);
        b.ForeColor = primary ? Color.FromArgb(7, 22, 25) : Color.White;
        b.Font = new Font("Segoe UI", 9, FontStyle.Bold);
        b.Cursor = Cursors.Hand;
    }
    private void StyleTextBox(TextBox t)
    {
        t.BackColor = Color.FromArgb(12, 18, 29);
        t.ForeColor = Color.White;
        t.BorderStyle = BorderStyle.FixedSingle;
        t.Font = new Font("Segoe UI", 9);
    }
    private void BrowseGame()
    {
        using var d = new FolderBrowserDialog { Description = "GTA VI / Old Wolf sürümünde game_scarlett_master.exe dosyasının bulunduğu klasörü seç" };
        if (d.ShowDialog(this) == DialogResult.OK) { gamePath.Text = d.SelectedPath; RefreshStatus(); }
    }
    private void BrowseExe()
    {
        using var d = new OpenFileDialog { Title = "victory.exe seç", Filter = "Victory executable|victory.exe|Uygulamalar|*.exe" };
        if (d.ShowDialog(this) == DialogResult.OK) { exePath.Text = d.FileName; RefreshStatus(); }
    }
    private void RefreshStatus()
    {
        var gameOk = File.Exists(Path.Combine(gamePath.Text, "game_scarlett_master.exe"));
        var exeOk = File.Exists(exePath.Text);
        var sdk = Path.Combine(Path.GetDirectoryName(exePath.Text) ?? "", "D3D12", "D3D12Core.dll");
        gameState.Text = gameOk ? "GTA VI BULUNDU" : "GTA VI KLASÖRÜ SEÇİLMEDİ";
        gameState.ForeColor = gameOk ? Accent : Color.FromArgb(231, 174, 91);
        exeState.Text = exeOk ? "HAZIR" : "EXE BULUNAMADI";
        exeState.ForeColor = exeOk ? Accent : Color.FromArgb(231, 174, 91);
        sdkState.Text = File.Exists(sdk) ? "HAZIR" : "D3D12Core.dll EKSİK";
        sdkState.ForeColor = File.Exists(sdk) ? Accent : Color.FromArgb(231, 174, 91);
        RefreshTelemetry();
        status.Text = gameOk && exeOk && File.Exists(launcher) ? "Başlatıcı hazır" : "Önce gerekli klasör ve dosyaları seç";
        launch.Enabled = exeOk && gameOk && File.Exists(launcher);
    }
    private void RefreshTelemetry()
    {
        var memory = NativeMemory.Read();
        ramState.Text = $"{memory.AvailableGb:0.0}/{memory.TotalGb:0.0} GB boş/toplam";
        ramState.ForeColor = memory.AvailableGb < 2.5 ? Color.FromArgb(231, 174, 91) : Accent;
        cpuState.Text = NativeMemory.CpuName();
        cpuState.ForeColor = Color.White;
    }

private async Task StartLauncher(bool forceDryRun)
    {
        RefreshStatus();
        if (!File.Exists(exePath.Text) || !File.Exists(launcher) || !File.Exists(Path.Combine(gamePath.Text, "game_scarlett_master.exe")))
        {
            MessageBox.Show(this, "GTA VI oyun klasörü (game_scarlett_master.exe), victory.exe veya başlatıcı bulunamadı.", "Eksik dosya", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            return;
        }
        var dry = forceDryRun || dryRun.Checked;
        var sdk = Path.Combine(Path.GetDirectoryName(exePath.Text) ?? "", "D3D12", "D3D12Core.dll");
        if (!dry && !File.Exists(sdk))
        {
            MessageBox.Show(this, "D3D12Core.dll eksik. Resmi Microsoft DirectX Agility SDK dosyasını victory.exe yanındaki D3D12 klasörüne koymadan gerçek başlatma yapılamaz.", "Agility SDK eksik", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            return;
        }
        if (!dry && MessageBox.Show(this, "Oyun başlatılacak. İlk gerçek denemede görüntü hatası veya sürücü kararsızlığı olursa oyunu kapat. Devam edilsin mi?", "Victory RX 580", MessageBoxButtons.YesNo, MessageBoxIcon.Warning) != DialogResult.Yes) return;

        var psi = new ProcessStartInfo("powershell.exe") { UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true, CreateNoWindow = true, WorkingDirectory = root };
        psi.ArgumentList.Add("-NoProfile");
        psi.ArgumentList.Add("-ExecutionPolicy");
        psi.ArgumentList.Add("Bypass");
        psi.ArgumentList.Add("-File");
        psi.ArgumentList.Add(launcher);
        psi.ArgumentList.Add("-GameDir");
        psi.ArgumentList.Add(gamePath.Text);
        psi.ArgumentList.Add("-Exe");
        psi.ArgumentList.Add(exePath.Text);
        psi.ArgumentList.Add("-Output");
        psi.ArgumentList.Add(resolution.SelectedIndex == 0 ? "1280x720" : "1920x1080");
        if (sound.Checked) psi.ArgumentList.Add("-Sound");
        if (shadows.Checked) psi.ArgumentList.Add("-SunShadow");
        if (quality.Checked) psi.ArgumentList.Add("-KeepQuality");
        if (indexed.Checked) psi.ArgumentList.Add("-IndexedMesh");
        if (dry) psi.ArgumentList.Add("-DryRun");

        launch.Enabled = false;
        dryCheck.Enabled = false;
        AppendLog(dry ? "Güvenli ön kontrol başlatılıyor..." : "Victory başlatılıyor...");
        AppendLog("Profil: " + (resolution.SelectedIndex == 0 ? "1280x720 FPS" : "1920x1080 kalite"));
        try
        {
            using var process = new Process { StartInfo = psi, EnableRaisingEvents = true };
            process.OutputDataReceived += (_, e) => { if (e.Data != null) BeginInvoke(new Action(() => AppendLog(e.Data))); };
            process.ErrorDataReceived += (_, e) => { if (e.Data != null) BeginInvoke(new Action(() => AppendLog("UYARI: " + e.Data))); };
            process.Start();
            process.BeginOutputReadLine();
            process.BeginErrorReadLine();
            await process.WaitForExitAsync();
            AppendLog($"İşlem tamamlandı. Çıkış kodu: {process.ExitCode}");
            if (process.ExitCode != 0) MessageBox.Show(this, "Başlatıcı hata ile kapandı. İşlem günlüğünü kontrol et.", "Başlatma hatası", MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
        catch (Exception ex)
        {
            AppendLog("HATA: " + ex.Message);
            MessageBox.Show(this, ex.Message, "Başlatma hatası", MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
        finally
        {
            launch.Enabled = true;
            dryCheck.Enabled = true;
            RefreshStatus();
        }
    }
    private void AppendLog(string text)
    {
        if (log.IsDisposed) return;
        log.AppendText($"[{DateTime.Now:HH:mm:ss}] {text}{Environment.NewLine}");
        log.SelectionStart = log.TextLength;
        log.ScrollToCaret();
    }
}

internal static class NativeMemory
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Auto)]
    private class MEMORYSTATUSEX
    {
        public uint dwLength = (uint)Marshal.SizeOf(typeof(MEMORYSTATUSEX));
        public uint dwMemoryLoad;
        public ulong ullTotalPhys;
        public ulong ullAvailPhys;
        public ulong ullTotalPageFile;
        public ulong ullAvailPageFile;
        public ulong ullTotalVirtual;
        public ulong ullAvailVirtual;
        public ulong ullAvailExtendedVirtual;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Auto, SetLastError = true)]
    private static extern bool GlobalMemoryStatusEx([In, Out] MEMORYSTATUSEX lpBuffer);

    public sealed record MemorySnapshot(double TotalGb, double AvailableGb, uint LoadPercent);

    public static MemorySnapshot Read()
    {
        var data = new MEMORYSTATUSEX();
        if (!GlobalMemoryStatusEx(data)) return new MemorySnapshot(0, 0, 0);
        const double gb = 1024d * 1024 * 1024;
        return new MemorySnapshot(data.ullTotalPhys / gb, data.ullAvailPhys / gb, data.dwMemoryLoad);
    }

    public static string CpuName()
    {
        try
        {
            return Microsoft.Win32.Registry.GetValue(@"HKEY_LOCAL_MACHINE\HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString", null)?.ToString()?.Trim()
                ?? $"{Environment.ProcessorCount} thread";
        }
        catch { return $"{Environment.ProcessorCount} thread"; }
    }
}
