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
using System.Windows.Input;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Threading;
using Drawing=System.Drawing;
using Forms=System.Windows.Forms;

namespace OpenHearing {
    sealed partial class Dashboard {
        enum Lamp { Idle, Ready, Attention, Error, Phone }
        readonly Dictionary<Lamp,Drawing.Icon> icons=new Dictionary<Lamp,Drawing.Icon>();
        Window panel;
        bool updating, linkReady, fault, exiting;
        Point anchor;
        Lamp? lastLamp;

        [DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr handle);

        // Reuse the white Material Symbol from the application tile. The corner
        // markers distinguish states even when the status colours look similar.
        static Drawing.Icon Indicator(Drawing.Icon original,Lamp lamp){
            string[] palette={"#596778","#008455","#B15D00","#C42B1C","#1266CC"};
            var color=Drawing.ColorTranslator.FromHtml(palette[(int)lamp]);
            using(var source=original.ToBitmap())
            using(var pixels=new Drawing.Bitmap(source,32,32))
            using(var image=new Drawing.Bitmap(32,32)){
                for(int y=0;y<32;++y)for(int x=0;x<32;++x){
                    var p=pixels.GetPixel(x,y);
                    double white=Math.Max(0,p.R-22)/233.0;
                    image.SetPixel(x,y,Drawing.Color.FromArgb(p.A,
                        (int)(color.R+(255-color.R)*white),(int)(color.G+(255-color.G)*white),
                        (int)(color.B+(255-color.B)*white)));
                }
                using(var g=Drawing.Graphics.FromImage(image))
                using(var outline=new Drawing.Pen(Drawing.Color.FromArgb(35,42,49),2)){
                    g.SmoothingMode=Drawing.Drawing2D.SmoothingMode.AntiAlias;
                    if(lamp==Lamp.Ready){
                        g.FillEllipse(Drawing.Brushes.SpringGreen,19,19,12,12);
                        g.DrawEllipse(outline,19,19,12,12);
                        g.DrawLines(outline,new[]{new Drawing.Point(21,25),new Drawing.Point(24,28),new Drawing.Point(29,22)});
                    }else if(lamp==Lamp.Attention){
                        var triangle=new[]{new Drawing.Point(24,16),new Drawing.Point(16,30),new Drawing.Point(31,30)};
                        g.FillPolygon(Drawing.Brushes.Gold,triangle);g.DrawPolygon(outline,triangle);
                    }else if(lamp==Lamp.Error){
                        g.FillEllipse(Drawing.Brushes.White,16,16,15,15);
                        using(var pen=new Drawing.Pen(color,3)){
                            g.DrawLine(pen,20,20,27,27);g.DrawLine(pen,27,20,20,27);
                        }
                    }else if(lamp==Lamp.Phone){
                        g.FillRectangle(Drawing.Brushes.DeepSkyBlue,20,15,10,15);
                        g.DrawRectangle(outline,20,15,10,15);g.DrawLine(outline,23,27,27,27);
                    }
                }
                var h=image.GetHicon();
                try{using(var wrapper=Drawing.Icon.FromHandle(h))return (Drawing.Icon)wrapper.Clone();}
                finally{DestroyIcon(h);}
            }
        }

        T Quick<T>(string name) where T:class {return (T)panel.FindName(name);}
        void InitTray(Drawing.Icon applicationIcon){
            using(var xaml=Assembly.GetExecutingAssembly().GetManifestResourceStream("Tray.xaml"))
                panel=(Window)XamlReader.Load(xaml);
            panel.Resources.MergedDictionaries.Add(win.Resources);
            Quick<Image>("Icon").Source=win.Icon;
            Quick<Slider>("Volume").Template=slider.Template;
            foreach(string side in new[]{"Left","Right"}){
                var cells=Quick<UniformGrid>(side+"Cells");
                for(int i=0;i<10;i++)cells.Children.Add(new Border{CornerRadius=new CornerRadius(1),Margin=new Thickness(0.7,0,0.7,0)});
                Quick<Border>(side+"Level").RenderTransform=Control<Border>(side+"Meter").RenderTransform;
            }
            foreach(Lamp lamp in Enum.GetValues(typeof(Lamp)))icons.Add(lamp,Indicator(applicationIcon,lamp));
            tray.MouseClick+=delegate(object sender,Forms.MouseEventArgs e){
                if(e.Button==Forms.MouseButtons.Left || e.Button==Forms.MouseButtons.Right)TogglePanel();
            };
            panel.Deactivated+=delegate{panel.Hide();};
            panel.Closing+=delegate(object sender,System.ComponentModel.CancelEventArgs e){
                if(!exiting){e.Cancel=true;panel.Hide();}
            };
            panel.PreviewKeyDown+=delegate(object sender,KeyEventArgs e){
                if(e.Key==Key.Escape){e.Handled=true;panel.Hide();}
            };
            panel.SizeChanged+=delegate{if(panel.IsVisible)PositionPanel();};
            Quick<Button>("Open").Click+=delegate{panel.Hide();if(InOptions)HideOptions();Show();};
            Quick<Button>("Options").Click+=delegate{panel.Hide();Show();OpenOptions();};
            Quick<Button>("Primary").Click+=delegate{
                if(InOptions)HideOptions();
                if(child==null && (EditingSets || NeedsSetup() || selected.Length==0)){
                    panel.Hide();Show();
                    if(!EditingSets && !NeedsSetup() && selected.Length==0)ShowSets();
                }else Toggle();
                UpdateTray();
            };
            Quick<Button>("Transfer").Click+=delegate{Phone();UpdateTray();};
            Quick<Button>("Mute").Click+=delegate{Mute();UpdateTray();};
            Quick<Slider>("Volume").ValueChanged+=delegate{
                if(!updating && mixer!=null && running && child!=null && !stopping && !released)
                    SetLevel((int)Quick<Slider>("Volume").Value);
            };
            Quick<Button>("Priority").Click+=delegate{
                panel.Hide();PhoneSettings();
            };
            Quick<Button>("Exit").Click+=delegate{panel.Hide();closing=true;win.Close();};
            UpdateTray();tray.Visible=true;
        }
        void DisposeTray(){
            exiting=true;panel.Close();tray.Visible=false;tray.Dispose();
            foreach(var icon in icons.Values)icon.Dispose();
        }
        void TogglePanel(){
            if(closing)return;
            if(panel.IsVisible){panel.Hide();return;}
            var mouse=Forms.Cursor.Position;
            anchor=new Point(mouse.X,mouse.Y);
            new System.Windows.Interop.WindowInteropHelper(panel).EnsureHandle();
            RefreshPanel();panel.UpdateLayout();PositionPanel();
            panel.Show();panel.Activate();PositionPanel();
        }
        void PositionPanel(){
            var src=PresentationSource.FromVisual(panel);
            if(src==null || src.CompositionTarget==null)return;
            var screen=Forms.Screen.FromPoint(new Drawing.Point((int)anchor.X,(int)anchor.Y)).WorkingArea;
            var transform=src.CompositionTarget.TransformFromDevice;
            var min=transform.Transform(new Point(screen.Left,screen.Top));
            var max=transform.Transform(new Point(screen.Right,screen.Bottom));
            var cursor=transform.Transform(anchor);
            double height=panel.ActualHeight>0?panel.ActualHeight:panel.DesiredSize.Height;
            panel.Left=Math.Max(min.X+8,Math.Min(cursor.X-panel.Width/2,max.X-panel.Width-8));
            double top=cursor.Y-height-12;
            panel.Top=Math.Max(min.Y+8,Math.Min(top<min.Y+8?cursor.Y+12:top,max.Y-height-8));
        }

        string Reading(string side){return Control<TextBlock>(side+"Value").Text;}
        bool Low(string side){
            int n;return Int32.TryParse(Reading(side).TrimEnd('%'),out n) && n<=20;
        }
        Lamp CurrentLamp(){
            if(fault)return Lamp.Error;
            if(stopping || setupRunning || restoringRadio)return Lamp.Attention;
            if(released && child!=null)return Lamp.Phone;
            if(linkReady){
                if(Low("Left") || Low("Right") || Reading("Left")=="Offline" || Reading("Right")=="Offline"
                    || lastStatus.StartsWith("One aid"))return Lamp.Attention;
                return Lamp.Ready;
            }
            return child==null || lastStatus.StartsWith("Waiting for Windows") ? Lamp.Idle : Lamp.Attention;
        }
        string ShortStatus(){
            if(fault)return lastStatus;
            if(stopping)return "Restoring Bluetooth…";
            if(released && child!=null)return "Released to phone";
            if(linkReady && (Low("Left") || Low("Right")))return "Low battery · "+lastStatus;
            if(linkReady && slider.Value==0)return "Muted";
            return String.IsNullOrEmpty(lastStatus)?"Disconnected":lastStatus;
        }
        void UpdateTray(){
            if(panel==null || exiting)return;
            var current=CurrentLamp();
            if(current!=lastLamp){tray.Icon=icons[current];lastLamp=current;}
            string levels=linkReady?" · L "+Reading("Left")+"  R "+Reading("Right"):"";
            string tip="OpenASHA · "+ShortStatus()+levels;
            tip=tip.Substring(0,Math.Min(63,tip.Length));
            if(tray.Text!=tip)tray.Text=tip;
            if(panel.IsVisible)RefreshPanel();
        }
        void RefreshPanel(){
            bool active=child!=null, canAdjust=active && running && !released && !stopping;
            var state=Quick<TextBlock>("State");
            state.Text=ShortStatus();state.ToolTip=lastStatus;
            var label=Quick<TextBlock>("Name");
            label.Text=profiles.ContainsKey(selected??"")?profiles[selected]:"OpenASHA";
            label.ToolTip=label.Text;
            var lamp=CurrentLamp();
            Quick<System.Windows.Shapes.Ellipse>("Dot").Fill=lamp==Lamp.Ready?Brush("Battery"):
                lamp==Lamp.Error?Brush("Danger"):lamp==Lamp.Attention?Brushes.DarkOrange:
                lamp==Lamp.Phone?Brush("Accent"):Brush("Sub");
            bool batteries=canAdjust && (linkReady || Reading("Left").EndsWith("%") || Reading("Right").EndsWith("%"));
            Quick<Border>("Readings").Visibility=batteries?Visibility.Visible:Visibility.Collapsed;
            foreach(string side in new[]{"Left","Right"}){
                var value=Quick<TextBlock>(side+"Value");
                value.Text=Reading(side);
                value.Foreground=Low(side)?Brushes.DarkOrange:Brush("Ink");
                var from=Control<UniformGrid>(side+"Cells").Children;
                var to=Quick<UniformGrid>(side+"Cells").Children;
                for(int i=0;i<10;i++)((Border)to[i]).Background=((Border)from[i]).Background;
            }
            Quick<Grid>("VolumeRow").Visibility=canAdjust?Visibility.Visible:Visibility.Collapsed;
            var mute=Quick<Button>("Mute");
            mute.Content=Control<Button>("Mute").Content;mute.ToolTip=Control<Button>("Mute").ToolTip;
            System.Windows.Automation.AutomationProperties.SetName(mute,slider.Value==0?"Unmute":"Mute");
            updating=true;
            Quick<Slider>("Volume").Value=slider.Value;
            Quick<TextBlock>("Percent").Text=(int)slider.Value+"%";
            updating=false;
            var transfer=Quick<Button>("Transfer");
            transfer.Visibility=phone.IsEnabled?Visibility.Visible:Visibility.Collapsed;
            transfer.Content=phone.Content;
            Quick<StackPanel>("Activity").Visibility=canAdjust?Visibility.Visible:Visibility.Collapsed;
            var actionButton=Quick<Button>("Primary");
            bool resume=transfer.IsEnabled && phone.IsEnabled && released;
            actionButton.Background=Brush(resume?"Card":"Accent");
            actionButton.Foreground=Brush(resume?"Ink":"OnAccent");
            transfer.Background=Brush(resume?"Accent":"Card");
            transfer.Foreground=Brush(resume?"OnAccent":"Ink");
            actionButton.IsEnabled=connect.IsEnabled && !setupRunning && !stopping;
            actionButton.Content=stopping?"Stopping…":active || startupRetry.IsEnabled?connect.Content:setupRunning?"Setting up…":
                EditingSets?"Manage hearing aids":NeedsSetup()?"Set up OpenASHA":selected.Length==0?"Add hearing aids":"Connect";
            Quick<Button>("Priority").Visibility=!setupRunning && !restoringRadio && (!active || released)?Visibility.Visible:Visibility.Collapsed;
            Quick<Button>("Options").IsEnabled=!EditingSets && (!active || running);
            Quick<Button>("Exit").IsEnabled=!setupRunning && !restoringRadio;
        }
    }
}
