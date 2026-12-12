// SPDX-License-Identifier: MIT
using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;

namespace OpenHearing {
    enum SignInMode { Dashboard, Tray, Off }

    // The current user's shortcut is the source of truth. Never replace an
    // entry that another installation or the user has repurposed.
    sealed class StartupShortcut {
        readonly string file, executable;
        internal StartupShortcut(string directory,string app){
            if(String.IsNullOrEmpty(directory))throw new IOException("Startup folder unavailable.");
            file=Path.Combine(directory,"OpenASHA.lnk");
            executable=Path.GetFullPath(app);
        }
        internal SignInMode Read(){return Access(null);}
        internal void Set(SignInMode mode){
            Access(mode);
            if(Read()!=mode)throw new IOException("Windows could not save the startup choice.");
        }
        SignInMode Access(SignInMode? choice){
            bool exists=File.Exists(file);
            if(!exists && (!choice.HasValue || choice==SignInMode.Off))return SignInMode.Off;
            if(exists && (File.GetAttributes(file)&FileAttributes.ReparsePoint)!=0)
                throw new IOException("The startup shortcut is a link to another file.");
            if(!exists)Directory.CreateDirectory(Path.GetDirectoryName(file));
            dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell",true));
            dynamic shortcut=null;
            try{
                shortcut=shell.CreateShortcut(file);
                string args=shortcut.Arguments;
                if(exists && (!String.Equals(shortcut.TargetPath,executable,StringComparison.OrdinalIgnoreCase)
                            || (args!="" && args!="--tray")))
                    throw new IOException("Another shortcut already uses the OpenASHA name.");
                if(!choice.HasValue)return args=="--tray"?SignInMode.Tray:SignInMode.Dashboard;
                if(choice.Value==SignInMode.Off){
                    File.Delete(file);
                }else{
                    shortcut.TargetPath=executable;
                    shortcut.WorkingDirectory=Path.GetDirectoryName(executable);
                    shortcut.WindowStyle=1;
                    shortcut.Arguments=choice.Value==SignInMode.Tray?"--tray":"";
                    shortcut.Description=choice.Value==SignInMode.Tray?
                        "Start OpenASHA in the notification area.":"Open the OpenASHA dashboard at sign-in.";
                    shortcut.Save();
                }
                return choice.Value;
            }finally{
                if(shortcut!=null)Marshal.FinalReleaseComObject((object)shortcut);
                Marshal.FinalReleaseComObject((object)shell);
            }
        }
    }

    sealed class Preferences {
        readonly string path;
        internal bool MinimizeToTray, ExitOnClose, WaitForAudio;
        internal string StartupPair="";
        internal Preferences(string folder){
            path=Path.Combine(folder,"preferences.ini");
            Read();
        }
        internal void Read(){
            string[] settings=File.Exists(path)?File.ReadAllLines(path):new string[0];
            MinimizeToTray=Array.IndexOf(settings,"minimize=tray")>=0;
            ExitOnClose=Array.IndexOf(settings,"close=exit")>=0;
            WaitForAudio=Array.IndexOf(settings,"wait=yes")>=0;
            var entry=Array.Find(settings,s=>s.StartsWith("connect=",StringComparison.Ordinal));
            StartupPair=entry!=null && SavedSets.ValidKey(entry.Substring(8))?entry.Substring(8):"";
        }
        internal void Save(bool tray,bool exit,bool wait,string startupPair=null){
            startupPair=startupPair??StartupPair;
            if(startupPair!="" && !SavedSets.ValidKey(startupPair))throw new ArgumentException("Invalid set.");
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            string temp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
            try{
                File.WriteAllLines(temp,new[]{tray?"minimize=tray":"minimize=taskview",
                    exit?"close=exit":"close=tray",wait?"wait=yes":"wait=no","connect="+startupPair});
                if(File.Exists(path))File.Replace(temp,path,null);
                else File.Move(temp,path);
                MinimizeToTray=tray;ExitOnClose=exit;WaitForAudio=wait;
                StartupPair=startupPair;
            }finally{if(File.Exists(temp))File.Delete(temp);}
        }
    }

    sealed partial class Dashboard {
        Preferences preferences;
        bool restoringRadio;
        bool InOptions {get{return Control<Grid>("OptionsPage").Visibility==Visibility.Visible;}}
        StartupShortcut Startup(){
            return new StartupShortcut(Environment.GetFolderPath(Environment.SpecialFolder.Startup),
                Assembly.GetExecutingAssembly().Location);
        }
        void InitOptions(){
            try{preferences=new Preferences(Path.Combine(root,"build","exclusive"));}
            catch(IOException){SetStatus("Could not read settings",false,true);}
            catch(UnauthorizedAccessException){SetStatus("Settings are unavailable",false,true);}
            var ver=Assembly.GetExecutingAssembly().GetName().Version;
            Control<TextBlock>("BuildNumber").Text="OpenASHA "+ver.ToString(3);
            Control<Button>("OpenSettings").Click+=delegate{OpenOptions();};
            Control<Button>("OptionsBack").Click+=delegate{HideOptions();};
            Control<Button>("StartupTiming").Click+=delegate{
                try{Settings("startupapps");}catch(Exception){Note("Open Windows Settings → Apps → Startup.",true);}
            };
            foreach(SignInMode option in Enum.GetValues(typeof(SignInMode))){
                var value=option;
                Control<RadioButton>("Start"+option).Click+=delegate{
                    try{Startup().Set(value);Note("Startup saved.");}
                    catch(Exception){Note("Could not change the OpenASHA startup shortcut. Check Windows startup.",true);}
                    ShowStartup();
                };
            }
            foreach(string key in new[]{"MinimizeTask","MinimizeTray","CloseTray","CloseExit"})
                Control<RadioButton>(key).Click+=delegate{SaveOptions(Control<CheckBox>("WaitSetting").IsChecked==true);};
            Control<CheckBox>("WaitSetting").Click+=delegate{SaveOptions(Control<CheckBox>("WaitSetting").IsChecked==true);};
            var startup=Control<CheckBox>("ConnectAtStartup");
            startup.Click+=delegate{
                SaveOptions(automatic.IsChecked==true,startup.IsChecked==true?selected:"");
            };
            automatic.Click+=delegate{SaveOptions(automatic.IsChecked==true);};
            Control<Button>("PhoneSettings").Click+=delegate{PhoneSettings();};
            Control<Button>("RadioRecovery").Click+=delegate{RecoverBluetooth();};
            win.PreviewKeyDown+=delegate(object sender,KeyEventArgs args){
                if(InOptions && args.Key==Key.Escape){args.Handled=true;HideOptions();}
            };
            ApplyOptions();
        }

        void Note(string text,bool warning=false){
            var note=Control<TextBlock>("OptionsMessage");
            note.Foreground=Brush(warning?"Danger":"Sub");
            note.Text=text;
        }
        void ShowStartup(){
            var group=Control<UniformGrid>("StartupOptions");
            var hint=Control<TextBlock>("StartupHint");
            try{
                SignInMode current=Startup().Read();
                group.IsEnabled=true;
                Control<RadioButton>("Start"+current).IsChecked=true;
                hint.Text=current==SignInMode.Dashboard?
                    "For Xbox mode, choose Start at log in in Windows startup. Swipe up to find OpenASHA.":
                    current==SignInMode.Tray?"Starts hidden. Use the icon beside the clock to open OpenASHA.":
                    "Open OpenASHA yourself from the Start menu.";
            }catch(Exception){
                group.IsEnabled=false;
                foreach(RadioButton choice in group.Children)choice.IsChecked=false;
                hint.Text="This copy cannot manage the shortcut. Check Windows startup.";
            }
        }
        void ApplyOptions(){
            var p=preferences;
            Control<RadioButton>(p!=null && p.MinimizeToTray?"MinimizeTray":"MinimizeTask").IsChecked=true;
            Control<RadioButton>(p!=null && p.ExitOnClose?"CloseExit":"CloseTray").IsChecked=true;
            Control<CheckBox>("WaitSetting").IsChecked=automatic.IsChecked=p!=null && p.WaitForAudio;
            var startup=Control<CheckBox>("ConnectAtStartup");
            startup.IsEnabled=!String.IsNullOrEmpty(selected) && profiles.ContainsKey(selected);
            startup.IsChecked=startup.IsEnabled && p!=null && p.StartupPair==selected;
        }
        void SaveOptions(bool wait,string startupPair=null){
            try{
                if(preferences==null)preferences=new Preferences(Path.Combine(root,"build","exclusive"));
                preferences.Save(Control<RadioButton>("MinimizeTray").IsChecked==true,
                                 Control<RadioButton>("CloseExit").IsChecked==true,wait,startupPair);
                Note(!String.IsNullOrEmpty(startupPair)?"Next launch will connect to this set. Other Bluetooth devices will pause.":"Settings saved.");
            }catch(Exception){
                if(InOptions)Note("Settings could not be saved.",true);
                else SetStatus("Settings could not be saved",false,true);
            }
            ApplyOptions();
        }
        void OpenOptions(){
            if(EditingSets || closing)return;
            CancelStartup();
            Control<Grid>("Player").Visibility=Visibility.Collapsed;
            Control<Grid>("OptionsPage").Visibility=Visibility.Visible;
            Control<ScrollViewer>("OptionsScroll").ScrollToTop();
            ShowStartup();ApplyOptions();OptionsAvailability();
            Note("Changes are saved automatically.");
            Control<Button>("OptionsBack").Focus();
        }
        void HideOptions(){
            Control<Grid>("OptionsPage").Visibility=Visibility.Collapsed;
            Control<Grid>("Player").Visibility=Visibility.Visible;
            Control<Button>("OpenSettings").Focus();
        }
        void OptionsAvailability(){
            bool idle=child==null && !setupRunning && !restoringRadio;
            Control<Button>("RadioRecovery").IsEnabled=idle;
            Control<Button>("PhoneSettings").IsEnabled=idle || (released && !stopping);
            Control<CheckBox>("WaitSetting").IsEnabled=automatic.IsEnabled;
            Control<Button>("OpenSettings").IsEnabled=child==null || running;
        }
        void PhoneSettings(){
            if((child!=null && !released) || stopping || setupRunning || restoringRadio)return;
            try{Process.Start(new ProcessStartInfo(Path.Combine(root,@"build\MediaPriority.exe"),"setup"){
                UseShellExecute=false,CreateNoWindow=true});}
            catch(Exception e){if(InOptions)Note(e.Message,true);else SetStatus(e.Message,false,true);}
        }
        void RecoverBluetooth(){
            if(child!=null || setupRunning || restoringRadio)return;
            if(MessageBox.Show(win,"Return the Bluetooth radio to its original Windows driver? Windows will ask for administrator approval. Pairings will stay in place.",
                "Restore Bluetooth",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)!=MessageBoxResult.Yes)return;
            restoringRadio=true;choose.IsEnabled=connect.IsEnabled=false;
            Note("Restoring Bluetooth…");SetStatus("Restoring Bluetooth…",false);
            var worker=new System.ComponentModel.BackgroundWorker();
            worker.DoWork+=delegate{
                var exe=Path.Combine(root,@"build\exclusive-radio.exe");
                RunSetupStep(exe,"request-restore","Restoring Bluetooth…","Windows could not restore Bluetooth.");
                RunSetupStep(exe,"original","Checking Bluetooth…","Check the Bluetooth adapter in Device Manager.");
            };
            worker.RunWorkerCompleted+=delegate(object sender,System.ComponentModel.RunWorkerCompletedEventArgs args){
                worker.Dispose();restoringRadio=false;
                choose.IsEnabled=connect.IsEnabled=true;
                string message=args.Error==null?"Windows Bluetooth is active":args.Error.Message;
                Note(message,args.Error!=null);SetStatus(message,false,args.Error!=null);
            };
            worker.RunWorkerAsync();
        }
    }
}
