using System.Diagnostics;
using System.Drawing;
using System.Windows.Forms;
using System.Runtime.InteropServices;

namespace VictoryControl;

internal static class Program
{
    [STAThread]
    private static void Main(string[] args)
    {
        ApplicationConfiguration.Initialize();
        if (args.Length == 2 && args[0] == "--render-preview")
        {
            using var form = new MainForm();
            form.StartPosition = FormStartPosition.Manual;
            form.Location = new Point(0, 0);
            form.Size = new Size(1280, 860);
            form.Show();
            Application.DoEvents();
            using var bitmap = new Bitmap(form.Width, form.Height);
            form.DrawToBitmap(bitmap, new Rectangle(0, 0, bitmap.Width, bitmap.Height));
            bitmap.Save(args[1], System.Drawing.Imaging.ImageFormat.Png);
            form.Close();
            return;
        }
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
    private readonly RichTextBox log = new() { ReadOnly = true, BorderStyle = BorderStyle.None, BackColor = Color.FromArgb(18, 20, 27), ForeColor = Color.FromArgb(190, 195, 205), Dock = DockStyle.Fill, Font = new Font("Consolas", 9.5f) };
    private readonly string launcher;
    private readonly string defaultExe;

    private static readonly Color Bg = Color.FromArgb(12, 13, 17);
    private static readonly Color Panel = Color.FromArgb(27, 30, 39);
    private static readonly Color Accent = Color.FromArgb(255, 150, 66);
    private static readonly Color Muted = Color.FromArgb(132, 140, 154);

    public MainForm()
    {
        Text = "VICTORY CONTROL  |  RX 580 EDITION";
        AutoScaleMode = AutoScaleMode.Dpi;
        MinimumSize = new Size(960, 700);
        Size = new Size(1280, 860);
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

    private void BuildUi()
    {
        // Responsive layout: avoid absolute positioning so Windows DPI/scaling cannot overlap controls.
        var shell = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 1, BackColor = Bg, Margin = Padding.Empty };
        shell.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 230));
        shell.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        Controls.Add(shell);

        var side = new Panel { Dock = DockStyle.Fill, BackColor = Color.FromArgb(22, 24, 31), Padding = new Padding(20) };
        shell.Controls.Add(side, 0, 0);
        var sideLayout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 1, RowCount = 4, BackColor = side.BackColor };
        sideLayout.RowStyles.Add(new RowStyle(SizeType.Absolute, 48));
        sideLayout.RowStyles.Add(new RowStyle(SizeType.Absolute, 30));
        sideLayout.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        sideLayout.RowStyles.Add(new RowStyle(SizeType.Absolute, 28));
        side.Controls.Add(sideLayout);
        sideLayout.Controls.Add(new Label { Text = "VICTORY", ForeColor = Accent, Font = new Font("Segoe UI", 19, FontStyle.Bold), Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleLeft }, 0, 0);
        sideLayout.Controls.Add(new Label { Text = "RX 580 CONTROL", ForeColor = Muted, Font = new Font("Segoe UI", 9, FontStyle.Bold), Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleLeft }, 0, 1);
        sideLayout.Controls.Add(new Label {
            Text = "PERFORMANS PROFİLLERİ\n\n• 720p FPS öncelikli\n• 1080p kalite profili\n• Bellek koruması\n• Güvenli ön kontrol\n\n\nSİSTEM\n\n• Yönetici izni gerekmez\n• Oyun dosyaları değiştirilmez\n• Ayarlar başlatıcıdan uygulanır",
            ForeColor = Muted, Font = new Font("Segoe UI", 9.5f), Dock = DockStyle.Fill, AutoSize = false
        }, 0, 2);
        sideLayout.Controls.Add(new Label { Text = "V1.1  •  WINDOWS X64", ForeColor = Color.FromArgb(86, 105, 126), Font = new Font("Segoe UI", 8, FontStyle.Bold), Dock = DockStyle.Fill, TextAlign = ContentAlignment.BottomLeft }, 0, 3);

        var main = new Panel { Dock = DockStyle.Fill, Padding = new Padding(24, 18, 24, 18), BackColor = Bg };
        shell.Controls.Add(main, 1, 0);
        var flow = new FlowLayoutPanel {
            Dock = DockStyle.Fill, AutoScroll = true, FlowDirection = FlowDirection.TopDown,
            WrapContents = false, BackColor = Bg, Padding = new Padding(0, 0, 8, 12), Margin = Padding.Empty
        };
        main.Controls.Add(flow);

        var header = new Panel { Height = 82, BackColor = Bg, Margin = new Padding(0, 0, 0, 8) };
        header.Controls.Add(new Label { Text = "Oyun kontrol merkezi", Font = new Font("Segoe UI", 24, FontStyle.Bold), ForeColor = Color.White, AutoSize = true, Location = new Point(0, 0) });
        header.Controls.Add(new Label { Text = "RX 580 için sade, kontrollü ve FPS öncelikli başlatma", ForeColor = Muted, AutoSize = true, Location = new Point(3, 48) });
        flow.Controls.Add(header);

        var statusCard = new Panel { Height = 104, BackColor = Panel, Padding = new Padding(12), Margin = new Padding(0, 0, 0, 10) };
        var statusGrid = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 5, RowCount = 1, BackColor = Panel };
        for (int i = 0; i < 5; i++) statusGrid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 20));
        statusCard.Controls.Add(statusGrid);
        AddStatusTile(statusGrid, "GTA VI", gameState, 0);
        AddStatusTile(statusGrid, "VICTORY MOTORU", exeState, 1);
        AddStatusTile(statusGrid, "AGILITY SDK", sdkState, 2);
        AddStatusTile(statusGrid, "İŞLEMCİ", cpuState, 3);
        AddStatusTile(statusGrid, "RAM", ramState, 4);
        flow.Controls.Add(statusCard);

        var gameCard = new Panel { Height = 148, BackColor = Panel, Padding = new Padding(14), Margin = new Padding(0, 0, 0, 10) };
        var gameLayout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 3, BackColor = Panel };
        gameLayout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        gameLayout.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 148));
        gameLayout.RowStyles.Add(new RowStyle(SizeType.Absolute, 28));
        gameLayout.RowStyles.Add(new RowStyle(SizeType.Percent, 50));
        gameLayout.RowStyles.Add(new RowStyle(SizeType.Percent, 50));
        gameLayout.Controls.Add(SectionLabel("1  |  HEDEF OYUN DOSYASI  •  OLD WOLF"), 0, 0);
        gameLayout.SetColumnSpan(gameLayout.GetControlFromPosition(0, 0)!, 2);
        StyleTextBox(gamePath); gamePath.Dock = DockStyle.Fill; gamePath.Margin = new Padding(0, 3, 10, 3);
        var browseGame = MakeButton("OYUN KLASÖRÜ", 0, 0, 140, 36, false); browseGame.Dock = DockStyle.Fill; browseGame.Margin = new Padding(0, 3, 0, 3);
        browseGame.Click += (_, _) => BrowseGame();
        StyleTextBox(exePath); exePath.Dock = DockStyle.Fill; exePath.Margin = new Padding(0, 3, 10, 3);
        var browseExe = MakeButton("EXE SEÇ", 0, 0, 140, 36, false); browseExe.Dock = DockStyle.Fill; browseExe.Margin = new Padding(0, 3, 0, 3);
        browseExe.Click += (_, _) => BrowseExe();
        gameLayout.Controls.Add(gamePath, 0, 1); gameLayout.Controls.Add(browseGame, 1, 1);
        gameLayout.Controls.Add(exePath, 0, 2); gameLayout.Controls.Add(browseExe, 1, 2);
        gameCard.Controls.Add(gameLayout);
        flow.Controls.Add(gameCard);

        var settingsCard = new Panel { Height = 196, BackColor = Panel, Padding = new Padding(14), Margin = new Padding(0, 0, 0, 10) };
        var settingsLayout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 4, BackColor = Panel };
        settingsLayout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
        settingsLayout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
        settingsLayout.RowStyles.Add(new RowStyle(SizeType.Absolute, 28));
        settingsLayout.RowStyles.Add(new RowStyle(SizeType.Absolute, 48));
        settingsLayout.RowStyles.Add(new RowStyle(SizeType.Absolute, 36));
        settingsLayout.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        var settingsTitle = SectionLabel("2  |  GÖRÜNTÜ VE PERFORMANS");
        settingsLayout.Controls.Add(settingsTitle, 0, 0); settingsLayout.SetColumnSpan(settingsTitle, 2);
        var resolutionPanel = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, BackColor = Panel, Margin = Padding.Empty };
        resolutionPanel.Controls.Add(new Label { Text = "Çözünürlük profili", ForeColor = Muted, AutoSize = true, Margin = new Padding(0, 0, 0, 2) });
        resolution.Items.Clear();
        resolution.Items.AddRange(new object[] { "1280x720  —  FPS öncelikli", "1920x1080  —  Görüntü kalitesi" });
        resolution.SelectedIndex = 0; resolution.Width = 300; resolution.DropDownStyle = ComboBoxStyle.DropDownList;
        resolution.BackColor = Color.FromArgb(42, 45, 55); resolution.ForeColor = Color.White;
        resolutionPanel.Controls.Add(resolution);
        settingsLayout.Controls.Add(resolutionPanel, 0, 1);
        var optionPanel = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, BackColor = Panel, Margin = Padding.Empty };
        foreach (var option in new[] { sound, shadows }) { option.ForeColor = Color.Gainsboro; option.AutoSize = true; option.Margin = new Padding(0, 1, 0, 3); optionPanel.Controls.Add(option); }
        settingsLayout.Controls.Add(optionPanel, 1, 1);
        var qualityPanel = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, BackColor = Panel, Margin = Padding.Empty };
        quality.ForeColor = Color.Gainsboro; quality.AutoSize = true; qualityPanel.Controls.Add(quality);
        settingsLayout.Controls.Add(qualityPanel, 0, 2);
        var indexedPanel = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, BackColor = Panel, Margin = Padding.Empty };
        indexed.ForeColor = Color.Gainsboro; indexed.AutoSize = true; indexedPanel.Controls.Add(indexed);
        settingsLayout.Controls.Add(indexedPanel, 1, 2);
        var note = new Label { Text = "Indexed Mesh deneysel bir A/B seçeneğidir; varsayılan olarak kapalıdır.", ForeColor = Color.FromArgb(224, 179, 100), AutoSize = true, Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleLeft, Font = new Font("Segoe UI", 8.5f) };
        settingsLayout.Controls.Add(note, 0, 3); settingsLayout.SetColumnSpan(note, 2);
        settingsCard.Controls.Add(settingsLayout);
        flow.Controls.Add(settingsCard);

        var actionCard = new Panel { Height = 106, BackColor = Panel, Padding = new Padding(14), Margin = new Padding(0, 0, 0, 10) };
        var actionLayout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 3, RowCount = 2, BackColor = Panel };
        actionLayout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        actionLayout.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 150));
        actionLayout.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 190));
        actionLayout.RowStyles.Add(new RowStyle(SizeType.Percent, 50));
        actionLayout.RowStyles.Add(new RowStyle(SizeType.Percent, 50));
        dryRun.ForeColor = Color.Gainsboro; dryRun.AutoSize = true; dryRun.Dock = DockStyle.Fill;
        actionLayout.Controls.Add(dryRun, 0, 0); actionLayout.SetColumnSpan(dryRun, 3);
        StyleButton(dryCheck, false); dryCheck.Dock = DockStyle.Fill; dryCheck.Margin = new Padding(0, 4, 8, 0);
        dryCheck.Click += async (_, _) => await StartLauncher(true);
        status.ForeColor = Color.FromArgb(94, 220, 170); status.Dock = DockStyle.Fill; status.TextAlign = ContentAlignment.MiddleLeft;
        StyleButton(launch, true); launch.Dock = DockStyle.Fill; launch.Margin = new Padding(8, 4, 0, 0);
        launch.Click += async (_, _) => await StartLauncher(false);
        actionLayout.Controls.Add(dryCheck, 0, 1); actionLayout.Controls.Add(status, 1, 1); actionLayout.Controls.Add(launch, 2, 1);
        actionCard.Controls.Add(actionLayout);
        flow.Controls.Add(actionCard);

        var logTitle = new Label { Text = "İŞLEM GÜNLÜĞÜ", ForeColor = Muted, Font = new Font("Segoe UI", 9, FontStyle.Bold), AutoSize = true, Height = 26, Margin = new Padding(0, 2, 0, 2) };
        flow.Controls.Add(logTitle);
        var logPanel = new Panel { Height = 150, BackColor = Panel, Padding = new Padding(10), Margin = new Padding(0, 0, 0, 10) };
        log.Dock = DockStyle.Fill; logPanel.Controls.Add(log); flow.Controls.Add(logPanel);

        var footer = new Label {
            Text = "Canlı RAM/CPU izleme açık • GPU sıcaklığı, VRAM ve gerçek FPS henüz bağlı değil.\nHedef dosyanın bulunması, GTA VI uyumluluğunun doğrulandığı anlamına gelmez.",
            ForeColor = Color.FromArgb(120, 140, 160), AutoSize = false, Height = 52, Margin = new Padding(0, 2, 0, 8)
        };
        flow.Controls.Add(footer);

        void ResizeItems()
        {
            int width = Math.Max(620, flow.ClientSize.Width - flow.Padding.Horizontal - 28);
            foreach (Control item in flow.Controls) item.Width = width;
        }
        flow.SizeChanged += (_, _) => ResizeItems();
        ResizeItems();
    }

    private Label SectionLabel(string text) => new() {
        Text = text, ForeColor = Accent, Font = new Font("Segoe UI", 9, FontStyle.Bold),
        AutoSize = true, Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleLeft
    };

    private void AddStatusTile(TableLayoutPanel parent, string title, Label value, int column)
    {
        var tile = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 1, RowCount = 2, BackColor = Panel, Padding = new Padding(4, 4, 8, 4), Margin = new Padding(0) };
        tile.RowStyles.Add(new RowStyle(SizeType.Absolute, 25));
        tile.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        tile.Controls.Add(new Label { Text = title, ForeColor = Muted, Font = new Font("Segoe UI", 8, FontStyle.Bold), Dock = DockStyle.Fill, AutoEllipsis = true, TextAlign = ContentAlignment.MiddleLeft }, 0, 0);
        value.Text = "Kontrol ediliyor"; value.ForeColor = Color.White;
        value.Font = new Font("Segoe UI", 9, FontStyle.Bold); value.Dock = DockStyle.Fill;
        value.AutoSize = false; value.AutoEllipsis = true;
        tile.Controls.Add(value, 0, 1);
        parent.Controls.Add(tile, column, 0);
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
        var b = new Button { Text = text, Location = new Point(x, y), Size = new Size(w, h), FlatStyle = FlatStyle.Flat, BackColor = primary ? Accent : Color.FromArgb(42, 45, 55), ForeColor = primary ? Color.FromArgb(7, 22, 25) : Color.White, Font = new Font("Segoe UI", 8.5f, FontStyle.Bold), Cursor = Cursors.Hand };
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
        t.BackColor = Color.FromArgb(18, 20, 27);
        t.ForeColor = Color.White;
        t.BorderStyle = BorderStyle.FixedSingle;
        t.Font = new Font("Segoe UI", 9);
    }
    private void BrowseGame()
    {
        using var d = new FolderBrowserDialog { Description = "Kendi oyun kurulumunda game_scarlett_master.exe dosyasının bulunduğu klasörü seç. Dosyanın bulunması oyun uyumluluğunu garanti etmez." };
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
        gameState.Text = gameOk ? "DOSYA BULUNDU" : "KLASÖR SEÇİLMEDİ";
        gameState.ForeColor = gameOk ? Accent : Color.FromArgb(255, 196, 86);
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
            MessageBox.Show(this, "Oyun klasöründe game_scarlett_master.exe, victory.exe veya başlatıcı bulunamadı. Bu kontrol tek başına GTA VI uyumluluğunu doğrulamaz.", "Eksik dosya", MessageBoxButtons.OK, MessageBoxIcon.Warning);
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
