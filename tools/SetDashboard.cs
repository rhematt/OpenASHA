// SPDX-License-Identifier: MIT
using System;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Automation;

namespace OpenHearing {
    sealed partial class Dashboard {
        SavedSets sets;
        string pendingName, pendingKey;
        Action onAccept, onBack;
        bool EditingSets { get {return Control<Grid>("SetPage").Visibility==Visibility.Visible;} }

        void InitSets() {
            sets=new SavedSets(Path.Combine(root,@"build\exclusive"));
            Control<Button>("SetBack").Click+=delegate{SetAction(onBack);};
            Control<Button>("SetCancel").Click+=delegate{SetAction(onBack);};
            Control<Button>("SetAccept").Click+=delegate{SetAction(onAccept);};
            Control<TextBox>("SetName").TextChanged+=delegate{Control<TextBlock>("SetError").Text="";};
            win.PreviewKeyDown+=delegate(object sender,KeyEventArgs args){
                if(!EditingSets)return;
                if(args.Key==Key.Escape){args.Handled=true;SetAction(onBack);}
                else if(args.Key==Key.Return && Control<TextBox>("SetName").IsKeyboardFocused){
                    args.Handled=true;SetAction(onAccept);
                }
            };
            LoadPairs();
        }

        void LoadPairs() {
            try {
                profiles=sets.Read();
                selected=sets.Preferred(profiles,selected);
            } catch(Exception ex) {
                profiles.Clear();selected="";
                SetStatus("Cannot read saved sets. "+ex.Message,false);
            }
            string name=selected.Length>0?profiles[selected]:profiles.Count==0?"Add hearing aids":"Hearing aids";
            Control<TextBlock>("PairLabel").Text=name;
            AutomationProperties.SetName(choose,name+", manage hearing aids");
            if(child==null)connect.Content=selected.Length>0?"Connect":"Add set";
        }

        void SetAction(Action action) {
            if(child!=null || action==null)return;
            try {action();}
            catch(Exception ex) {
                string message=ex is ArgumentException?ex.Message:"Could not update this set. Check its files and try again.";
                if(EditingSets)Control<TextBlock>("SetError").Text=message;
                else SetStatus(message,false);
            }
        }

        void CloseSets() {
            Control<Grid>("SetPage").Visibility=Visibility.Collapsed;
            Control<Grid>("Player").Visibility=Visibility.Visible;
            Control<TextBox>("SetName").Clear();
            onAccept=onBack=null;
            choose.Focus();
        }

        void Page(string title,string hint,string accept,Action confirm,Action back) {
            var rows=Control<StackPanel>("SetRows");
            rows.Children.Clear();
            Control<ScrollViewer>("SetScroll").ScrollToTop();
            Control<TextBlock>("SetTitle").Text=title;
            Control<TextBlock>("SetHint").Text=hint;
            Control<TextBlock>("SetError").Text="";
            Control<Grid>("Player").Visibility=Visibility.Collapsed;
            Control<Grid>("SetPage").Visibility=Visibility.Visible;
            Control<ScrollViewer>("SetScroll").Visibility=Visibility.Visible;
            Control<StackPanel>("SetForm").Visibility=Visibility.Collapsed;
            var ok=Control<Button>("SetAccept");
            ok.Content=accept;ok.Background=Brush("Accent");ok.Foreground=Brush("OnAccent");
            ok.Visibility=confirm==null?Visibility.Collapsed:Visibility.Visible;
            Control<Button>("SetCancel").Visibility=back==null?Visibility.Collapsed:Visibility.Visible;
            onAccept=confirm;onBack=back??CloseSets;
            Control<Button>("SetBack").Focus();
        }

        static string Description(string key) {
            return key=="default"?"Original set":"Set "+key.ToUpperInvariant();
        }

        Button RowButton(string text,string description,Action click) {
            var button=new Button {MinHeight=44,Padding=new Thickness(10,6,10,6),ToolTip=description};
            AutomationProperties.SetName(button,description);
            button.Content=new TextBlock {Text=text,TextTrimming=TextTrimming.CharacterEllipsis};
            button.Click+=delegate{SetAction(click);};
            return button;
        }

        void ShowSets() {
            CancelStartup();
            if(child!=null)return;
            LoadPairs();
            Page("Hearing aids",profiles.Count==0?"Add a pair to get started.":"Choose a set to use for playback.",
                 "Add hearing aids",PrepareScan,null);
            foreach(var item in profiles.OrderByDescending(p=>p.Key==selected).ThenBy(p=>p.Value)) {
                string key=item.Key,name=item.Value;
                bool ready=sets.Complete(key);
                var row=new DockPanel {Margin=new Thickness(0,0,0,10)};
                var remove=RowButton("Remove","Remove "+name,delegate{RemovePage(key);});
                remove.Foreground=Brush("Danger");
                DockPanel.SetDock(remove,Dock.Right);row.Children.Add(remove);
                if(ready){
                    var rename=RowButton("Rename","Rename "+name,delegate{EditName(key,name,false);});
                    rename.Margin=new Thickness(6,0,6,0);
                    DockPanel.SetDock(rename,Dock.Right);row.Children.Add(rename);
                }
                string info=(ready?(key==selected?"Selected · ":""):"Incomplete · ")+Description(key);
                var use=RowButton(name,name+", "+info,delegate{
                    sets.Select(key);selected=key;LoadPairs();CloseSets();details.Clear();SetStatus("Disconnected",false);
                });
                use.IsEnabled=ready;
                var label=(TextBlock)use.Content;
                label.FontWeight=FontWeights.SemiBold;label.MaxWidth=183;
                var group=new StackPanel();
                use.Content=null;group.Children.Add(label);
                group.Children.Add(new TextBlock {Text=info,FontSize=12,Foreground=Brush(key==selected?"Accent":"Sub")});
                use.Content=group;
                row.Children.Add(use);
                Control<StackPanel>("SetRows").Children.Add(row);
            }
        }

        void Form(string name,string description,bool edit) {
            Control<ScrollViewer>("SetScroll").Visibility=Visibility.Collapsed;
            Control<StackPanel>("SetForm").Visibility=Visibility.Visible;
            Control<TextBlock>("SetSource").Text=name;
            Control<TextBlock>("SetSourceInfo").Text=description;
            Control<StackPanel>("NameBox").Visibility=edit?Visibility.Visible:Visibility.Collapsed;
            if(edit) {
                var box=Control<TextBox>("SetName");
                box.MaxLength=SavedSets.MaxName;
                box.Text=name.Length<=box.MaxLength?name:"";
                box.Focus();box.SelectAll();
            } else Control<Button>("SetCancel").Focus();
        }

        void RemovePage(string key) {
            string name=profiles[key];
            Page("Remove this set?","OpenASHA will forget this set on this PC. To use it again, you’ll need to pair it again.",
                 "Remove set",delegate{
                     if(preferences!=null && preferences.StartupPair==key)
                         preferences.Save(preferences.MinimizeToTray,preferences.ExitOnClose,preferences.WaitForAudio,"");
                     sets.Remove(key);
                     if(key==selected){selected=null;details.Clear();}
                     ShowSets();SetStatus("Set removed",false);
                 },ShowSets);
            Form(name,Description(key)+" · Windows and phone pairings stay unchanged.",false);
            Control<Button>("SetAccept").Background=Brush("Danger");
            Control<Button>("SetAccept").Foreground=Brush("Surface");
        }

        void PrepareScan() {
            if(child!=null)return;
            Page("Add hearing aids","Put both hearing aids into pairing mode. Scanning pauses other Bluetooth devices briefly.",
                 "Scan for hearing aids",delegate{CloseSets();found.Clear();Start("scan","default");},ShowSets);
            Form("Find a matching left and right aid","You’ll choose the set and its name before pairing.",false);
        }

        void Candidates() {
            if(found.Count==0){SetStatus("No complete ASHA pair found",false);return;}
            Page("Choose a set","Select your hearing aids to give them a name.",null,null,ShowSets);
            foreach(var item in found) {
                string key=item.Key,name=item.Value;
                string label=name+" · "+key.ToUpperInvariant();
                var option=RowButton(label,label,delegate{EditName(key,name,true);});
                option.Margin=new Thickness(0,0,0,8);
                Control<StackPanel>("SetRows").Children.Add(option);
            }
        }

        void EditName(string key,string original,bool adding) {
            Action cancel=adding?(Action)Candidates:ShowSets;
            Page(adding?"Name your hearing aids":"Rename set",
                 adding?"Pairing both aids pauses other Bluetooth devices briefly. No test sound will play.":
                        "Choose a name you’ll recognise when switching sets.",
                 adding?"Pair and save":"Save name",delegate{
                     string name=SavedSets.Validate(Control<TextBox>("SetName").Text,profiles,adding?null:key);
                     if(adding) {
                         pendingName=name;pendingKey=key;
                         CloseSets();Start("enroll",key);
                     } else {
                         sets.Rename(key,name);ShowSets();SetStatus("Set renamed",false);
                     }
                 },cancel);
            Form(original,Description(key),true);
        }

        void FinishEnrollment(bool ok) {
            try {
                if(ok && pendingKey!=null && pendingKey==saved) {
                    selected=saved;
                    sets.Rename(saved,pendingName);
                    sets.Select(saved);
                    SetStatus("Pair saved",false);
                } else if(ok)SetStatus("Could not confirm the saved set",false);
            } catch(Exception) {
                SetStatus("Pair saved. Check its name in Hearing aids.",false);
            } finally {
                pendingKey=pendingName=null;
                LoadPairs();
            }
        }
    }
}
