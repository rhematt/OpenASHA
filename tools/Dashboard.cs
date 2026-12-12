// SPDX-License-Identifier: MIT
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Ellipse=System.Windows.Shapes.Ellipse;
using System.Windows.Threading;
using Microsoft.Win32;
using Forms=System.Windows.Forms;
using FilePath=System.IO.Path;

namespace OpenHearing {
    sealed partial class Dashboard {
        readonly Window win;
        readonly string root=AppDomain.CurrentDomain.BaseDirectory;
        readonly DispatcherTimer timer=new DispatcherTimer { Interval=TimeSpan.FromMilliseconds(90) };
        readonly Dictionary<string,string> details=new Dictionary<string,string>();
        readonly Dictionary<string,string> found=new Dictionary<string,string>();
        Dictionary<string,string> profiles=new Dictionary<string,string>();
        readonly Forms.NotifyIcon tray=new Forms.NotifyIcon();
        readonly Slider slider;
        readonly Button connect,phone,choose;
        readonly TextBlock status;
        readonly CheckBox automatic;
        string selected, action, saved, lastStatus="";
        bool closing, stopping, changing, released, running, draining;
        int last=-1, previous=30;
        volatile string error;
        Mixer mixer;
        Process child;
        T Control<T>(string name) where T:class {return (T)win.FindName(name);}
        System.Windows.Media.Brush Brush(string name) { return (System.Windows.Media.Brush)win.FindResource(name); }
        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h,int n,ref int value,int size);
        bool startingHidden, setupRunning, setupOffered;
        bool dark;
        void Theme() {
            dark=Convert.ToInt32(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","AppsUseLightTheme",1))==0;
            if(dark) {
                win.Resources["Danger"]=new SolidColorBrush(Color.FromRgb(255,153,153));
                string[] keys={"Surface","Card","Line","Ink","Sub","Accent","OnAccent","Battery"};
                string[] hex={"#202020","#2B2B2B","#444444","#FFFFFF","#CACACA","#60CDFF","#10202B","#6CD58E"};
                for(int i=0;i<keys.Length;i++)win.Resources[keys[i]]=new SolidColorBrush((Color)ColorConverter.ConvertFromString(hex[i]));
            }
        }
        Dashboard(bool allowStartup=false) {
            using(var stream=Assembly.GetExecutingAssembly().GetManifestResourceStream("Listener.xaml")) win=(Window)XamlReader.Load(stream);
            Theme();
            var icon=System.Drawing.Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location);
            win.Icon=System.Windows.Interop.Imaging.CreateBitmapSourceFromHIcon(icon.Handle,Int32Rect.Empty,BitmapSizeOptions.FromEmptyOptions());
            Control<Image>("Logo").Source=win.Icon;
            win.SourceInitialized+=delegate { int value=dark?1:0; DwmSetWindowAttribute(new System.Windows.Interop.WindowInteropHelper(win).Handle,20,ref value,4); };
            connect=Control<Button>("Connect"); phone=Control<Button>("Phone"); choose=Control<Button>("Profiles");
            status=Control<TextBlock>("Status"); slider=Control<Slider>("Level"); automatic=Control<CheckBox>("Automatic");
            foreach(string side in new[]{"Left","Right"}) {
                var panel=Control<UniformGrid>(side+"Cells");
                for(int i=0;i<10;i++)panel.Children.Add(new Border {CornerRadius=new CornerRadius(1),Margin=new Thickness(0.55,0,0.55,0),Background=Brush("Line")});
            }
            InitSets();
            InitOptions();
            InitTray(icon);
            win.StateChanged+=delegate {
                if(win.WindowState==WindowState.Minimized && preferences!=null && preferences.MinimizeToTray)win.Hide();
            };
            win.Closing+=delegate(object sender,System.ComponentModel.CancelEventArgs e) {
                if(!closing && !setupRunning && !restoringRadio && preferences!=null && preferences.ExitOnClose)
                    closing=true;
                if(!closing){e.Cancel=true;win.Hide();return;}
                if(child!=null){e.Cancel=true;Stop();}
            };
            Application.Current.SessionEnding+=delegate{closing=true;if(child!=null)Stop();};
            win.Closed+=delegate {startupRetry.Stop();timer.Stop();DisposeTray();if(mixer!=null)mixer.Dispose();icon.Dispose();};
            win.Loaded+=delegate {
                if(startingHidden){
                    win.Hide();win.Opacity=1;win.ShowActivated=true;startingHidden=false;
                }
                OpenMixer();
                if(allowStartup){
                    allowStartup=false;
                    if(CanConnectAtStartup())BeginStartup();
                }
                if(win.IsVisible)OfferSetup();
            };
            slider.ValueChanged+=delegate { if(!changing && mixer!=null)SetLevel((int)slider.Value); };
            Control<Button>("Mute").Click+=delegate {Mute();};
            connect.Click+=delegate{Toggle();};
            phone.Click+=delegate{Phone();};
            choose.Click+=delegate{if(OpenMixer() && Ready())ShowSets();};
            Control<Button>("Mixer").Click+=delegate {Settings("apps-volume");};
            Control<Button>("Sound").Click+=delegate {Settings("sound");};
            Control<Button>("Input").Click+=delegate {Settings("sound");};
            Control<Button>("Details").Click+=delegate {Details();};
            win.Activated+=delegate{
                if(mixer!=null)UpdateInput();
                else if(win.IsLoaded && !closing && !setupRunning && !restoringRadio)OpenMixer();
                if(InOptions)ShowStartup();
            };
        }
        // On handhelds the window may be launched before Windows Audio is ready.
        // Let activation or Connect retry without requiring a desktop restart.
        bool OpenMixer(){
            if(mixer!=null)return true;
            try{mixer=new Mixer();}
            catch(Exception){
                SetStatus("Windows audio unavailable. Select Connect to retry.",false,true);
                return false;
            }
            timer.Tick+=Poll;timer.Start();UpdateInput();
            if(lastStatus.StartsWith("Windows audio unavailable"))SetStatus("Disconnected",false);
            return true;
        }
        void Show(){
            if(closing)return;
            if(panel!=null)panel.Hide();
            win.ShowInTaskbar=true;win.Show();win.WindowState=WindowState.Normal;win.Activate();
            OfferSetup();
        }
        string BindingFile {
            get { return FilePath.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
                @"OpenASHA Radio\binding.txt"); }
        }
        string PreparationMarker { get {return FilePath.Combine(root,@"build\setup-pending");} }

        bool NeedsSetup(){
            return File.Exists(PreparationMarker) ||
                   !File.Exists(FilePath.Combine(root,@"build\exclusive\venv\Scripts\python.exe")) ||
                   !File.Exists(BindingFile);
        }
        void OfferSetup(){
            if(!setupOffered && !setupRunning && NeedsSetup())Ready();
        }
        void RunSetupStep(string program,string arguments,string message,string failure){
            win.Dispatcher.BeginInvoke((Action)delegate{SetStatus(message,false);});
            var info=new ProcessStartInfo(program,arguments){
                WorkingDirectory=root,UseShellExecute=false,CreateNoWindow=true
            };
            using(var tool=Process.Start(info)){
                tool.WaitForExit();
                if(tool.ExitCode!=0)throw new InvalidOperationException(failure);
            }
        }
        void PreparePlayback(){
            string tools=FilePath.Combine(root,"build");
            string radio=FilePath.Combine(tools,"exclusive-radio.exe");
            RunSetupStep(radio,"detect","Checking Bluetooth…",
                "Make sure the supported MediaTek adapter is on and using its original Windows driver.");
            RunSetupStep(FilePath.Combine(tools,"speaker-level.exe"),"--check","Checking speakers…",
                "Select the built-in speakers as the default Windows output.");
            RunSetupStep(FilePath.Combine(tools,"live-audio.exe"),"--probe","Checking Windows audio…",
                "Windows playback capture is unavailable. Check your audio output and try again.");
            File.WriteAllText(PreparationMarker,"pending");
            RunSetupStep(FilePath.Combine(Environment.SystemDirectory,"cmd.exe"),"/d /c call \"Prepare OpenASHA.cmd\"",
                "Preparing playback software…","Check your internet connection and 64-bit Python 3.11 installation.");
            if(!File.Exists(BindingFile))
                RunSetupStep(FilePath.Combine(tools,"RegisterListener.exe"),"install","Waiting for administrator approval…",
                    "The Bluetooth helper could not be installed. Check the Windows approval prompt.");
            RunSetupStep(radio,"original","Checking the Bluetooth helper…",
                "The adapter doesn’t match the installed helper. See the recovery guide before connecting.");
            File.Delete(PreparationMarker);
        }
        bool Ready(){
            if(setupRunning || restoringRadio)return false;
            if(!NeedsSetup())return true;
            setupOffered=true;
            SetStatus("Setup required",false);
            if(!win.IsVisible || MessageBox.Show(win,
                "Prepare this PC for playback?\n\nOpenASHA needs 64-bit Python 3.11 and internet access. Setup checks the speakers and adapter, downloads the playback software and asks for administrator approval to install the Bluetooth helper.\n\nYour Bluetooth connections will stay active during setup.",
                "OpenASHA setup",MessageBoxButton.YesNo,MessageBoxImage.Information,MessageBoxResult.No)!=MessageBoxResult.Yes)
                return false;
            setupRunning=true;connect.IsEnabled=choose.IsEnabled=false;
            var worker=new System.ComponentModel.BackgroundWorker();
            worker.DoWork+=delegate{PreparePlayback();};
            worker.RunWorkerCompleted+=delegate(object sender,System.ComponentModel.RunWorkerCompletedEventArgs args){
                worker.Dispose();
                setupRunning=false;choose.IsEnabled=connect.IsEnabled=true;
                if(args.Error!=null){
                    SetStatus("Setup incomplete",false,true);
                    if(win.IsVisible)MessageBox.Show(win,args.Error.Message+"\n\nOpen Set up hearing aids from Start to retry.",
                        "OpenASHA setup",MessageBoxButton.OK,MessageBoxImage.Warning);
                    setupOffered=false;
                    return;
                }
                LoadPairs();SetStatus(selected.Length>0?"Ready":"Ready to add hearing aids",false);
            };
            worker.RunWorkerAsync();
            return false;
        }
        void Settings(string page){Process.Start(new ProcessStartInfo("ms-settings:"+page){UseShellExecute=true});}
        void UpdateInput(){
            try{var input=Control<TextBlock>("Microphone");input.Text=Mixer.InputName();input.ToolTip=input.Text+" • Windows call input";}catch(COMException){}
        }
        void SetStatus(string value,bool active,bool problem=false){
            linkReady=active;fault=problem;
            OptionsAvailability();
            lastStatus=value;status.Text=value;status.ToolTip=value;
            Control<Ellipse>("Dot").Fill=active?Brush("Battery"):Brush("Sub");
            UpdateTray();
        }
        void SetLevel(int value){
            if(mixer!=null && mixer.Level!=value)mixer.Level=value;
            changing=true;slider.Value=value;changing=false;
            Control<TextBlock>("Value").Text=value+"%";
            Control<Button>("Mute").Content=value==0?"\uE74F":value<35?"\uE993":value<70?"\uE994":"\uE995";
            Control<Button>("Mute").ToolTip=value==0?"Unmute hearing aids":"Mute hearing aids";
            UpdateTray();
        }
        void Mute(){if(mixer==null)return;int n=mixer.Level;if(n>0)previous=n;SetLevel(n==0?previous:0);}
        void Meters(int left,int right){
            ((ScaleTransform)Control<Border>("LeftMeter").RenderTransform).ScaleX=left/100.0;
            ((ScaleTransform)Control<Border>("RightMeter").RenderTransform).ScaleX=right/100.0;
        }
        void Battery(string side,string raw){
            int n;bool valid=int.TryParse(raw,out n)&&n>=0&&n<=100;
            var label=Control<TextBlock>(side+"Value");
            label.Text=valid?n+"%":raw=="offline"?"Offline":raw=="reading"?"…":"—";
            label.ToolTip=valid?side+" battery":"Battery unavailable";
            var cells=Control<UniformGrid>(side+"Cells").Children;
            for(int i=0;i<10;i++)((Border)cells[i]).Background=valid&&i*10<n?(n<=20?Brushes.DarkOrange:Brush("Battery")):Brush("Line");
            if(!valid)Control<TextBlock>(side+"Signal").Text="";
            UpdateTray();
        }
        static string PhoneLinkStatus(){
            // Only check the current desktop. A running process alone does not
            // establish that it has a handle open on the radio.
            try{
                using(var current=Process.GetCurrentProcess()){
                    var hosts=Process.GetProcessesByName("PhoneExperienceHost");
                    try{
                        foreach(var host in hosts)
                            if(!host.HasExited && host.SessionId==current.SessionId)return "Running";
                        return "Not running";
                    }finally{foreach(var host in hosts)host.Dispose();}
                }
            }catch(Exception){return "Unknown";}
        }
        void Details(){
            var text=new System.Text.StringBuilder();
            text.AppendLine(lastStatus).AppendLine();
            text.AppendLine("Audio    ASHA · G.722 · 16 kHz stereo");
            text.AppendLine("Input    "+Control<TextBlock>("Microphone").Text);
            text.AppendLine("Phone Link    "+PhoneLinkStatus());
            foreach(string side in new[]{"left","right"}){
                text.AppendLine().AppendLine(side=="left"?"Left":"Right");
                foreach(string property in new[]{"Maker","Model","Firmware","Delay","PACS","ASCS","HAS"}){
                    string value;
                    if(details.TryGetValue(side+" "+property,out value))text.AppendLine(property+"    "+value);
                }
            }
            text.AppendLine().AppendLine("Release to phone frees both aids. Start playback on your phone, then use Resume to return.");
            text.AppendLine().AppendLine("The app pauses other Bluetooth devices. Pause media before Stop to prevent speaker playback.");
            MessageBox.Show(win,text.ToString(),"Device details");
        }
        // Only a new, fully configured process may start a saved pair. Never
        // use Toggle here: its other actions include scanning and stopping.
        readonly DispatcherTimer startupRetry=new DispatcherTimer { Interval=TimeSpan.FromSeconds(1) };
        bool CanConnectAtStartup(){
            return !closing && !setupRunning && !restoringRadio && child==null && !InOptions && !EditingSets &&
                   preferences!=null && !String.IsNullOrEmpty(selected) && preferences.StartupPair==selected &&
                   profiles.ContainsKey(selected) && !NeedsSetup();
        }
        void BeginStartup(){
            if(mixer!=null){ConnectSaved(true);return;}
            var elapsed=Stopwatch.StartNew();
            startupRetry.Tick+=delegate{
                if(!CanConnectAtStartup()){CancelStartup();return;}
                if(OpenMixer()){
                    CancelStartup();
                    ConnectSaved(true);
                }else if(elapsed.Elapsed.TotalSeconds>=20){
                    CancelStartup();
                    SetStatus("Windows audio unavailable. Select Connect to retry.",false,true);
                }else SetStatus("Waiting for Windows audio…",false);
            };
            startupRetry.Start();
            connect.Content="Cancel";
            SetStatus("Waiting for Windows audio…",false);
        }
        void CancelStartup(){
            if(!startupRetry.IsEnabled)return;
            startupRetry.Stop();
            connect.Content="Connect";
            SetStatus("Disconnected",false);
        }
        void Toggle(){
            if(startupRetry.IsEnabled){CancelStartup();return;}
            if(restoringRadio)return;
            if(InOptions)HideOptions();
            if(child!=null){Stop();return;}
            if(EditingSets || !OpenMixer())return;
            if(!Ready()){mixer.Muted=true;return;}
            if(!profiles.ContainsKey(selected)){PrepareScan();return;}
            ConnectSaved(false);
        }
        void ConnectSaved(bool startup){
            SetLevel(Math.Min(30,mixer.Level));previous=30;mixer.Muted=false;
            Start(automatic.IsChecked==true?"auto":"play",selected,startup);
        }
        void Send(string s){
            try{child.StandardInput.WriteLine(s);child.StandardInput.Flush();}catch(IOException){}catch(InvalidOperationException){}
        }
        void Phone(){
            if(!phone.IsEnabled||child==null)return;
            phone.IsEnabled=false;
            if(released){released=false;Send("resume");phone.Content="Release to phone";SetStatus("Reconnecting…",false);}
            else {Send("phone"); SetStatus("Releasing both aids…",false);}
        }
        void Start(string mode,string key,bool startup=false) {
            if(child!=null)return;
            action=mode; running=mode=="play" || mode=="auto";saved=null;
            released=false;draining=false;error=null;last=-1;details.Clear();
            var info=new ProcessStartInfo(FilePath.Combine(root,@"build\exclusive\venv\Scripts\python.exe"),
                    @"-u -B tools\live_listener.py --action "+action+" --profile "+key+(startup?" --startup":"")) {
                WorkingDirectory=root,UseShellExecute=false,CreateNoWindow=true,
                RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true,
                StandardOutputEncoding=System.Text.Encoding.UTF8
            };
            info.EnvironmentVariables["PYTHONIOENCODING"]="utf-8";
            child=new Process {StartInfo=info};
            child.OutputDataReceived+=Receive;child.ErrorDataReceived+=Receive;
            try{child.Start();child.BeginOutputReadLine();child.BeginErrorReadLine();}
            catch(Exception e){child.Dispose();child=null;mixer.Muted=true;SetStatus(e.Message,false,true);return;}
            choose.IsEnabled=false;automatic.IsEnabled=false;connect.Content=running?"Stop":"Cancel";
            SetStatus("Starting…",false);
            if(running){last=mixer.Level;Send(last.ToString());}
        }
        void Receive(object sender,DataReceivedEventArgs args){
            string s=args.Data;
            if(s==null || !s.StartsWith("UI "))return;
            s=s.Substring(3);
            if(s.StartsWith("ERROR ")){if(sender==child)error=s.Substring(6);return;}
            win.Dispatcher.BeginInvoke((Action)delegate{
                if(child!=sender||stopping)return;
                string[] p=s.Split(new[]{' '},4);
                string side=p.Length>1 && p[1]=="left"?"Left":"Right";
                if(p[0]=="METER"&&p.Length>=3){Meters(int.Parse(p[1]),int.Parse(p[2]));return;}
                if(p[0]=="DETAIL"&&p.Length>=4){details[p[1]+" "+p[2]]=p[3];return;}
                if(p[0]=="BATTERY"&&p.Length>=3){Battery(side,p[2]);return;}
                if(p[0]=="SIGNAL"&&p.Length>=3){Control<TextBlock>(side+"Signal").Text=p[2]+" dBm";return;}
                if(p[0]=="FOUND"&&p.Length>=3){found[p[1]]=s.Substring(15);return;}
                if(p[0]=="SAVED"&&p.Length>=3){saved=p[1];return;}
                if(p[0]=="PHONE"){
                    released=true;phone.Content="Resume on PC";phone.IsEnabled=true;Meters(0,0);
                    SetStatus("Released · waiting for Resume",false);return;
                }
                if(s.StartsWith("Starting Bluetooth") || s.StartsWith("Checking iPhone")){
                    released=false;phone.IsEnabled=false;phone.Content="Release to phone";
                }
                if(s.StartsWith("Both aids ready")||s.StartsWith("Streaming")||s.StartsWith("No Windows audio")){
                    phone.IsEnabled=true;
                    SetStatus(s.StartsWith("Streaming to one")?"One aid · reconnecting the other":
                        s.StartsWith("Streaming")?"Streaming to both aids":"Connected · waiting for audio",true);return;
                }
                if(s.StartsWith("Windows Bluetooth restored"))return;
                SetStatus(s.Replace("...","…"),false);
            });
        }
        void Stop(){
            if(stopping||child==null)return;
            stopping=true;phone.IsEnabled=false;connect.IsEnabled=false;
            SetStatus("Restoring Bluetooth…",false);
            try{mixer.Muted=true;}catch(COMException){}
            try{child.StandardInput.Close();}catch(IOException){}
        }
        void Poll(object sender,EventArgs e){
            try{
                if(child!=null && child.HasExited){
                    // Finish the asynchronous reads, then let the dispatcher
                    // handle final FOUND / SAVED messages before disposing.
                    if(!draining){child.WaitForExit();draining=true;return;}
                    bool ok=child.ExitCode==0;
                    child.Dispose();child=null;mixer.Muted=true;
                    phone.IsEnabled=false;phone.Content="Release to phone";connect.Content="Connect";
                    stopping=false;choose.IsEnabled=true;connect.IsEnabled=true;automatic.IsEnabled=true;
                    Meters(0,0);Battery("Left","");Battery("Right","");
                    if(closing){win.Close();return;}
                    if(!ok && error=="Bluetooth busy (4319)" && PhoneLinkStatus()=="Running")
                        error="Bluetooth busy (4319) · Try closing Phone Link";
                    SetStatus(ok?"Disconnected":error??"Check the listener log",false,!ok);
                    if(action=="enroll")FinishEnrollment(ok);
                    else {
                        LoadPairs();
                        if(ok && action=="scan"){Show();Candidates();}
                    }
                    return;
                }
                if(stopping)return;
                mixer.Tick();
                int n=mixer.Level;
                if(n!=(int)slider.Value)SetLevel(n);
                if(child==null){
                    if(!mixer.Muted){
                        if(EditingSets || InOptions || restoringRadio || !profiles.ContainsKey(selected))mixer.Muted=true;
                        else Toggle();
                    }
                    return;
                }
                if(!running)return;
                if(mixer.Muted){Stop();return;}
                if(n!=last){Send(n.ToString());last=n;}
            }catch(Exception ex){Stop();SetStatus(ex.Message,false,true);}
        }
        [STAThread] static int Main(string[] args){
            bool startInTray=Array.IndexOf(args,"--tray")>=0;
            bool first;
            using(var activate=new System.Threading.EventWaitHandle(false,System.Threading.EventResetMode.AutoReset,@"Local\OpenASHA-Show"))
            using(var lockfile=new System.Threading.Mutex(true,@"Local\OpenASHA-Listener",out first)){
                if(!first){
                    if(!startInTray)activate.Set();
                    return 0;
                }
                try{
                    var app=new Application();
                    var ui=new Dashboard(Array.IndexOf(args,"--setup")<0);
                    if(Array.IndexOf(args,"--setup")>=0 && !ui.NeedsSetup()){
                        ui.SetStatus("Setup complete",false);
                    }
                     {
                        var wait=System.Threading.ThreadPool.RegisterWaitForSingleObject(activate,
                            delegate{ui.win.Dispatcher.BeginInvoke((Action)ui.Show);},null,-1,false);
                        if(startInTray) {
                            ui.startingHidden=true;ui.win.ShowInTaskbar=false;
                            ui.win.ShowActivated=false;ui.win.Opacity=0;
                        }
                        try{app.Run(ui.win);}finally{wait.Unregister(null);}
                    }
                    return 0;
                }catch(Exception e){
                    File.WriteAllText(FilePath.Combine(AppDomain.CurrentDomain.BaseDirectory,"build","dashboard-error.txt"),e.ToString());
                    MessageBox.Show(e.Message,"OpenASHA");
                    return 1;
                }
            }
        }
    }
}
