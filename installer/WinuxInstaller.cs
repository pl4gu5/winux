using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("winux Setup")]
[assembly: AssemblyDescription("Standalone installer for winux - LinuxShell for Windows")]
[assembly: AssemblyProduct("winux")]
[assembly: AssemblyVersion("0.1.0.0")]
[assembly: AssemblyFileVersion("0.1.0.0")]

namespace WinuxInstaller
{
    static class Program
    {
        public const string Version = "0.1.0";
        public const string AppName = "winux";
        public const string WtGuid = "{7c4d9f1a-3b2e-4f88-9a51-000000000001}";

        [STAThread]
        static int Main(string[] args)
        {
            if (args.Length > 0 && (args[0] == "--silent" || args[0] == "/S" || args[0] == "/silent"))
            {
                string dir = Path.Combine(
                    Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                    "Programs", "winux");
                var opts = new InstallOptions
                {
                    InstallDir = dir,
                    AddToPath = true,
                    AddTerminalProfile = true,
                    CreateStartMenuShortcut = true,
                    CreateDesktopShortcut = false,
                    CreateRc = true,
                    EnsureWinget = true
                };
                bool ok = InstallerEngine.Run(opts, msg => Console.WriteLine(msg), pct => { });
                return ok ? 0 : 1;
            }

            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new SetupForm());
            return 0;
        }
    }

    class InstallOptions
    {
        public string InstallDir;
        public bool AddToPath;
        public bool AddTerminalProfile;
        public bool CreateStartMenuShortcut;
        public bool CreateDesktopShortcut;
        public bool CreateRc;
        public bool EnsureWinget;
    }

    class SetupForm : Form
    {
        private TextBox txtDir;
        private CheckBox chkPath, chkWt, chkStartMenu, chkDesktop, chkRc, chkWinget;
        private ProgressBar progress;
        private TextBox txtLog;
        private Button btnInstall, btnLaunch, btnClose;
        private string installedExePath;

        public SetupForm()
        {
            Text = "winux Setup (v" + Program.Version + ")";
            Size = new Size(560, 565);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Color.FromArgb(18, 22, 30);
            ForeColor = Color.FromArgb(228, 232, 238);
            Font = new Font("Segoe UI", 9.5f, FontStyle.Regular);

            try
            {
                using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("winux.ico"))
                {
                    if (s != null) Icon = new Icon(s);
                }
            }
            catch { }

            // Header panel
            var header = new Panel
            {
                Dock = DockStyle.Top,
                Height = 86,
                BackColor = Color.FromArgb(24, 30, 44)
            };
            var pic = new PictureBox
            {
                Size = new Size(54, 54),
                Location = new Point(22, 16),
                SizeMode = PictureBoxSizeMode.Zoom
            };
            if (Icon != null) pic.Image = Icon.ToBitmap();
            var lblTitle = new Label
            {
                Text = "winux",
                Font = new Font("Segoe UI", 19f, FontStyle.Bold),
                ForeColor = Color.FromArgb(74, 222, 128),
                Location = new Point(90, 14),
                AutoSize = true
            };
            var lblSub = new Label
            {
                Text = "LinuxShell for Windows  •  v" + Program.Version + "  •  Standalone Installer",
                Font = new Font("Segoe UI", 9.5f, FontStyle.Regular),
                ForeColor = Color.FromArgb(165, 178, 198),
                Location = new Point(92, 50),
                AutoSize = true
            };
            header.Controls.Add(pic);
            header.Controls.Add(lblTitle);
            header.Controls.Add(lblSub);
            Controls.Add(header);

            // Install directory
            var lblDir = new Label
            {
                Text = "Install location:",
                Location = new Point(24, 106),
                AutoSize = true,
                ForeColor = Color.FromArgb(210, 218, 230)
            };
            txtDir = new TextBox
            {
                Text = Path.Combine(
                    Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                    "Programs", "winux"),
                Location = new Point(24, 130),
                Size = new Size(412, 26),
                BackColor = Color.FromArgb(28, 34, 48),
                ForeColor = Color.White,
                BorderStyle = BorderStyle.FixedSingle
            };
            var btnBrowse = new Button
            {
                Text = "Browse...",
                Location = new Point(444, 128),
                Size = new Size(80, 27),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(36, 44, 62),
                ForeColor = Color.White
            };
            btnBrowse.FlatAppearance.BorderColor = Color.FromArgb(62, 74, 98);
            btnBrowse.Click += (s, e) =>
            {
                using (var dlg = new FolderBrowserDialog())
                {
                    dlg.SelectedPath = txtDir.Text;
                    if (dlg.ShowDialog() == DialogResult.OK)
                        txtDir.Text = dlg.SelectedPath;
                }
            };
            Controls.Add(lblDir);
            Controls.Add(txtDir);
            Controls.Add(btnBrowse);

            // Options
            int y = 172;
            chkPath = MakeCheck("Add winux to user PATH (recommended)", 24, y, true); y += 26;
            chkWt = MakeCheck("Register Windows Terminal profile", 24, y, true); y += 26;
            chkStartMenu = MakeCheck("Create Start Menu shortcut", 24, y, true); y += 26;
            chkDesktop = MakeCheck("Create Desktop shortcut", 24, y, true); y += 26;
            chkWinget = MakeCheck("Ensure winget (App Installer) is available for 'apt'", 24, y, true); y += 26;
            chkRc = MakeCheck("Create starter ~/.winuxrc config (if missing)", 24, y, true); y += 34;

            progress = new ProgressBar
            {
                Location = new Point(24, y),
                Size = new Size(500, 18),
                Style = ProgressBarStyle.Continuous
            };
            y += 28;

            txtLog = new TextBox
            {
                Location = new Point(24, y),
                Size = new Size(500, 108),
                Multiline = true,
                ReadOnly = true,
                ScrollBars = ScrollBars.Vertical,
                BackColor = Color.FromArgb(12, 15, 22),
                ForeColor = Color.FromArgb(165, 225, 185),
                Font = new Font("Consolas", 8.5f),
                BorderStyle = BorderStyle.FixedSingle,
                Text = "Ready to install winux v" + Program.Version + " (no admin rights required)." + Environment.NewLine
            };
            Controls.Add(progress);
            Controls.Add(txtLog);

            // Buttons
            int btnY = 478;
            btnInstall = new Button
            {
                Text = "Install",
                Location = new Point(316, btnY),
                Size = new Size(102, 34),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(34, 197, 94),
                ForeColor = Color.FromArgb(10, 16, 22),
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold)
            };
            btnInstall.FlatAppearance.BorderSize = 0;
            btnInstall.Click += OnInstallClick;

            btnLaunch = new Button
            {
                Text = "Launch winux",
                Location = new Point(196, btnY),
                Size = new Size(112, 34),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(56, 189, 248),
                ForeColor = Color.FromArgb(10, 16, 22),
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold),
                Visible = false
            };
            btnLaunch.FlatAppearance.BorderSize = 0;
            btnLaunch.Click += (s, e) =>
            {
                if (!string.IsNullOrEmpty(installedExePath) && File.Exists(installedExePath))
                {
                    Process.Start(new ProcessStartInfo
                    {
                        FileName = installedExePath,
                        WorkingDirectory = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),
                        UseShellExecute = true
                    });
                }
                Close();
            };

            btnClose = new Button
            {
                Text = "Cancel",
                Location = new Point(426, btnY),
                Size = new Size(98, 34),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(36, 44, 62),
                ForeColor = Color.White
            };
            btnClose.FlatAppearance.BorderColor = Color.FromArgb(62, 74, 98);
            btnClose.Click += (s, e) => Close();

            Controls.Add(btnLaunch);
            Controls.Add(btnInstall);
            Controls.Add(btnClose);
        }

        private CheckBox MakeCheck(string text, int x, int y, bool isChecked)
        {
            var cb = new CheckBox
            {
                Text = text,
                Location = new Point(x, y),
                AutoSize = true,
                Checked = isChecked,
                ForeColor = Color.FromArgb(220, 226, 236)
            };
            Controls.Add(cb);
            return cb;
        }

        private void LogLine(string msg)
        {
            if (InvokeRequired) { BeginInvoke(new Action<string>(LogLine), msg); return; }
            txtLog.AppendText(msg + Environment.NewLine);
        }

        private void SetProgress(int pct)
        {
            if (InvokeRequired) { BeginInvoke(new Action<int>(SetProgress), pct); return; }
            progress.Value = Math.Max(0, Math.Min(100, pct));
        }

        private async void OnInstallClick(object sender, EventArgs e)
        {
            btnInstall.Enabled = false;
            txtDir.Enabled = false;
            var opts = new InstallOptions
            {
                InstallDir = txtDir.Text.Trim(),
                AddToPath = chkPath.Checked,
                AddTerminalProfile = chkWt.Checked,
                CreateStartMenuShortcut = chkStartMenu.Checked,
                CreateDesktopShortcut = chkDesktop.Checked,
                EnsureWinget = chkWinget.Checked,
                CreateRc = chkRc.Checked
            };

            // Check if winux.exe is currently running
            var running = Process.GetProcessesByName("winux");
            if (running.Length > 0)
            {
                var dr = MessageBox.Show(
                    "winux.exe is currently running. Close running winux instances and continue?",
                    "winux Setup",
                    MessageBoxButtons.YesNo,
                    MessageBoxIcon.Warning);
                if (dr == DialogResult.Yes)
                {
                    foreach (var p in running)
                    {
                        try { p.Kill(); p.WaitForExit(3000); } catch { }
                    }
                }
                else
                {
                    btnInstall.Enabled = true;
                    txtDir.Enabled = true;
                    return;
                }
            }

            txtLog.Clear();
            bool ok = await Task.Run(() => InstallerEngine.Run(opts, LogLine, SetProgress));
            if (ok)
            {
                installedExePath = Path.Combine(opts.InstallDir, "winux.exe");
                btnLaunch.Visible = true;
                btnInstall.Text = "Installed";
                btnClose.Text = "Finish";
                LogLine("Done! Restart open terminals to pick up PATH changes.");
            }
            else
            {
                btnInstall.Enabled = true;
                txtDir.Enabled = true;
                MessageBox.Show("Installation encountered an error. See the log for details.", "winux Setup",
                    MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }
    }

    static class InstallerEngine
    {
        public static bool Run(InstallOptions opts, Action<string> log, Action<int> setPct)
        {
            try
            {
                setPct(5);
                Directory.CreateDirectory(opts.InstallDir);
                string exePath = Path.Combine(opts.InstallDir, "winux.exe");
                string icoPath = Path.Combine(opts.InstallDir, "winux.ico");

                log("Extracting winux.exe...");
                ExtractResource("winux.exe", exePath);
                setPct(25);

                log("Extracting winux.ico...");
                ExtractResource("winux.ico", icoPath);
                setPct(32);

                // Copy default mappings.toml if not present
                string userProfile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
                string cfgDir = Path.Combine(userProfile, ".config", "winux");
                Directory.CreateDirectory(cfgDir);
                string mappingsPath = Path.Combine(cfgDir, "mappings.toml");
                if (!File.Exists(mappingsPath))
                {
                    log("Installing default mappings.toml...");
                    ExtractResource("mappings.toml", mappingsPath);
                }
                setPct(40);

                // Starter ~/.winuxrc
                if (opts.CreateRc)
                {
                    string rcPath = Path.Combine(userProfile, ".winuxrc");
                    if (!File.Exists(rcPath))
                    {
                        log("Creating starter ~/.winuxrc...");
                        ExtractResource("winuxrc.example", rcPath);
                    }
                    else
                    {
                        log("Keeping existing ~/.winuxrc.");
                    }
                }
                setPct(48);

                // Add to user PATH
                if (opts.AddToPath)
                {
                    log("Updating user PATH...");
                    AddToUserPath(opts.InstallDir);
                }
                setPct(58);

                // Shortcuts
                if (opts.CreateStartMenuShortcut)
                {
                    string smDir = Path.Combine(
                        Environment.GetFolderPath(Environment.SpecialFolder.Programs));
                    CreateShortcut(Path.Combine(smDir, "winux.lnk"), exePath, icoPath, userProfile);
                    log("Created Start Menu shortcut.");
                }
                if (opts.CreateDesktopShortcut)
                {
                    string deskDir = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
                    CreateShortcut(Path.Combine(deskDir, "winux.lnk"), exePath, icoPath, userProfile);
                    log("Created Desktop shortcut.");
                }
                setPct(70);

                // Windows Terminal profile
                if (opts.AddTerminalProfile)
                {
                    log("Checking Windows Terminal profile...");
                    RegisterTerminalProfile(exePath, icoPath, log);
                }
                setPct(80);

                // Ensure winget
                if (opts.EnsureWinget)
                {
                    EnsureWinget(log);
                }
                setPct(92);

                // Write uninstaller & register in Add/Remove Programs
                WriteUninstaller(opts.InstallDir);
                RegisterUninstallEntry(opts.InstallDir, exePath, icoPath);
                log("Registered in Windows Installed Apps (per-user).");
                setPct(100);
                return true;
            }
            catch (Exception ex)
            {
                log("ERROR: " + ex.Message);
                return false;
            }
        }

        private static void ExtractResource(string resName, string destPath)
        {
            using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream(resName))
            {
                if (s == null) throw new Exception("Embedded resource missing: " + resName);
                using (var fs = File.Create(destPath))
                {
                    s.CopyTo(fs);
                }
            }
        }

        [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Auto)]
        private static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam,
            uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);

        private static void AddToUserPath(string dir)
        {
            string current = Environment.GetEnvironmentVariable("Path", EnvironmentVariableTarget.User) ?? "";
            string normDir = dir.TrimEnd('\\');
            var parts = current.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries);
            foreach (var p in parts)
            {
                if (string.Equals(p.TrimEnd('\\'), normDir, StringComparison.OrdinalIgnoreCase))
                    return;
            }
            string updated = string.IsNullOrEmpty(current) ? normDir : current.TrimEnd(';') + ";" + normDir;
            Environment.SetEnvironmentVariable("Path", updated, EnvironmentVariableTarget.User);
            UIntPtr res;
            SendMessageTimeout((IntPtr)0xffff, 0x001A, UIntPtr.Zero, "Environment", 0x0002, 2000, out res);
        }

        private static void CreateShortcut(string lnkPath, string targetExe, string iconPath, string workDir)
        {
            string escLnk = lnkPath.Replace("'", "''");
            string escExe = targetExe.Replace("'", "''");
            string escIco = iconPath.Replace("'", "''");
            string escDir = workDir.Replace("'", "''");
            string ps = "$ws=New-Object -ComObject WScript.Shell;" +
                        "$s=$ws.CreateShortcut('" + escLnk + "');" +
                        "$s.TargetPath='" + escExe + "';" +
                        "$s.WorkingDirectory='" + escDir + "';" +
                        "$s.IconLocation='" + escIco + ",0';" +
                        "$s.Description='winux - LinuxShell for Windows';" +
                        "$s.Save()";
            RunPowerShell(ps, false);
        }

        private static void RegisterTerminalProfile(string exePath, string icoPath, Action<string> log)
        {
            string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            string[] candidates =
            {
                Path.Combine(local, @"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json"),
                Path.Combine(local, @"Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json"),
                Path.Combine(local, @"Microsoft\Windows Terminal\settings.json")
            };
            string settings = null;
            foreach (var c in candidates) { if (File.Exists(c)) { settings = c; break; } }
            if (settings == null)
            {
                log("Windows Terminal settings.json not found; skipping.");
                return;
            }
            string ps =
                "$p='" + settings.Replace("'", "''") + "';" +
                "$j=Get-Content -Raw $p | ConvertFrom-Json;" +
                "$existing=$j.profiles.list | Where-Object { $_.name -eq 'winux' };" +
                "if (-not $existing) {" +
                "  $obj=[PSCustomObject]@{ guid='" + Program.WtGuid + "'; name='winux'; commandline='" + exePath.Replace("'", "''") + "'; icon='" + icoPath.Replace("'", "''") + "'; startingDirectory='%USERPROFILE%' };" +
                "  $j.profiles.list += $obj;" +
                "  Copy-Item $p ($p + '.bak') -Force;" +
                "  $j | ConvertTo-Json -Depth 16 | Set-Content -Path $p -Encoding UTF8;" +
                "  Write-Output 'ADDED'" +
                "} else { Write-Output 'EXISTS' }";
            string outText = RunPowerShell(ps, true);
            if (outText.Contains("ADDED")) log("Registered Windows Terminal profile 'winux'.");
            else if (outText.Contains("EXISTS")) log("Windows Terminal profile 'winux' already exists.");
            else log("Could not update Windows Terminal profile automatically.");
        }

        private static void EnsureWinget(Action<string> log)
        {
            string check = RunPowerShell("if (Get-Command winget -ErrorAction SilentlyContinue) { 'OK:' + (& winget --version) } else { 'MISSING' }", true).Trim();
            if (check.StartsWith("OK:"))
            {
                log("winget detected: " + check.Substring(3).Trim());
                return;
            }
            log("winget not found — downloading Microsoft App Installer...");
            string ps =
                "$ProgressPreference='SilentlyContinue';" +
                "$t=Join-Path $env:TEMP 'Microsoft.DesktopAppInstaller.msixbundle';" +
                "Invoke-WebRequest -Uri 'https://aka.ms/getwinget' -OutFile $t -UseBasicParsing;" +
                "Add-AppxPackage -Path $t;" +
                "Remove-Item -Force $t -ErrorAction SilentlyContinue;" +
                "Write-Output 'INSTALLED'";
            string res = RunPowerShell(ps, true);
            if (res.Contains("INSTALLED")) log("Installed winget (App Installer).");
            else log("Warning: could not auto-install winget. Install 'App Installer' from Microsoft Store.");
        }

        private static void WriteUninstaller(string installDir)
        {
            string script =
                "$ErrorActionPreference='SilentlyContinue'\r\n" +
                "$dir='" + installDir.Replace("'", "''") + "'\r\n" +
                "$p=[Environment]::GetEnvironmentVariable('Path','User')\r\n" +
                "if ($p) {\r\n" +
                "  $np=($p -split ';' | Where-Object { $_ -and ($_.TrimEnd('\\') -ne $dir.TrimEnd('\\')) }) -join ';'\r\n" +
                "  [Environment]::SetEnvironmentVariable('Path',$np,'User')\r\n" +
                "}\r\n" +
                "Remove-Item (Join-Path ([Environment]::GetFolderPath('Programs')) 'winux.lnk') -Force\r\n" +
                "Remove-Item (Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'winux.lnk') -Force\r\n" +
                "Remove-Item 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\winux' -Recurse -Force\r\n" +
                "Start-Process cmd.exe -ArgumentList \"/c timeout /t 1 >nul & rmdir /s /q `\"$dir`\"\" -WindowStyle Hidden\r\n";
            File.WriteAllText(Path.Combine(installDir, "uninstall.ps1"), script, Encoding.UTF8);
        }

        private static void RegisterUninstallEntry(string installDir, string exePath, string icoPath)
        {
            using (var key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\winux"))
            {
                key.SetValue("DisplayName", "winux - LinuxShell for Windows");
                key.SetValue("DisplayVersion", Program.Version);
                key.SetValue("Publisher", "pl4gu5");
                key.SetValue("InstallLocation", installDir);
                key.SetValue("DisplayIcon", icoPath + ",0");
                key.SetValue("URLInfoAbout", "https://github.com/pl4gu5/winux");
                key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                string uninst = "powershell.exe -ExecutionPolicy Bypass -File \"" + Path.Combine(installDir, "uninstall.ps1") + "\"";
                key.SetValue("UninstallString", uninst);
            }
        }

        private static string RunPowerShell(string script, bool capture)
        {
            var psi = new ProcessStartInfo
            {
                FileName = "powershell.exe",
                Arguments = "-NoProfile -ExecutionPolicy Bypass -Command \"" + script.Replace("\"", "\\\"") + "\"",
                UseShellExecute = false,
                CreateNoWindow = true,
                RedirectStandardOutput = capture,
                RedirectStandardError = capture
            };
            using (var p = Process.Start(psi))
            {
                string stdout = capture ? p.StandardOutput.ReadToEnd() : "";
                if (capture) p.StandardError.ReadToEnd();
                p.WaitForExit();
                return stdout;
            }
        }
    }
}
