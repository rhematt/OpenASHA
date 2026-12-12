// SPDX-License-Identifier: MIT
// Playback state only. Never send Play, Toggle, volume, notification or call commands.
using System;
using System.IO;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;
using Windows.Devices.Bluetooth;
using Windows.Devices.Bluetooth.GenericAttributeProfile;
using Windows.Devices.Enumeration;
using Windows.Media.Control;
using Windows.Storage.Streams;
using Status = Windows.Media.Control.GlobalSystemMediaTransportControlsSessionPlaybackStatus;

internal static class MediaPriority {
    static readonly string Folder = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "exclusive");
    static readonly string Pin = Path.Combine(Folder, "phone-media.dpapi");
    static readonly Guid Service = new Guid("89D3502B-0F36-433A-8EF4-C502AD55F8DC");
    static readonly Guid Remote = new Guid("9B3C81D8-57B1-4A8A-B8DF-0E56F7CA51C2");
    static readonly Guid Update = new Guid("2F7CABCE-808D-411F-9A0C-BB92BA96C102");
    static string result = "Unavailable";
    static int Finish(int code,string message) { result=message; return code; }

    static async Task<int> WindowsPlayer(string mode) {
        var manager = await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
        var current = manager.GetCurrentSession();
        if (mode=="pc-check") return Finish(0, current==null ? "No Windows media session" :
                "Windows media session " + current.GetPlaybackInfo().PlaybackStatus);
        if (mode=="pc-pause") {
            if(current==null) return Finish(3,"No Windows player");
            var info = current.GetPlaybackInfo();
            if(info.PlaybackStatus!=Status.Playing) return Finish(0,"Already idle");
            if(!info.Controls.IsPauseEnabled ||
                manager.GetSessions().Count(s=>s.GetPlaybackInfo().PlaybackStatus==Status.Playing)!=1)
                return Finish(3,"No single pausable PC player");
            if(!await current.TryPauseAsync()) return Finish(3,"Pause declined");
            for(int i=0;i<15;i++) {
                await Task.Delay(60);
                var status=current.GetPlaybackInfo().PlaybackStatus;
                if(status==Status.Paused || status==Status.Stopped || status==Status.Closed)
                    return Finish(0,"Windows pause confirmed");
            }
            return Finish(3,"Windows pause unconfirmed");
        }
        // Baseline after a release. Continuous playback cannot cause a takeover.
        bool armed=false;
        int playing=0;
        while(true) {
            current=manager.GetCurrentSession();
            Status state=current==null ? Status.Closed : current.GetPlaybackInfo().PlaybackStatus;
            if(state==Status.Closed || state==Status.Stopped || state==Status.Paused) {
                armed=true;
                playing=0;
            } else if(armed && state==Status.Playing) {
                if(++playing>=3) return Finish(0,"New Windows playback");
            } else playing=0;
            await Task.Delay(50);
        }
    }
    static byte[] Bytes(IBuffer input) {
        using(var reader=DataReader.FromBuffer(input)){
            byte[] value=new byte[reader.UnconsumedBufferLength];reader.ReadBytes(value);return value;
        }
    }
    static IBuffer Buffer(params byte[] input) {
        using(var writer=new DataWriter()){writer.WriteBytes(input);return writer.DetachBuffer();}
    }
    internal static int State(byte[] data) {
        if(data.Length<5 || data[0]!=0 || data[1]!=1 || data[2]!=0 || data[4]!=44) return -1;
        return data[3]==48 ? 0 : data[3]==49 ? 1 : -1;
    }
    internal static bool CanRequestPause(int playback,int support) {
        // Remote Command notifications are change reports. Apple does not
        // promise a fresh list on every subscription. Honour an explicit no.
        return playback==1 && support!=0;
    }
    static async Task<GattCharacteristic> Characteristic(GattDeviceService svc, Guid uuid) {
        var list=await svc.GetCharacteristicsForUuidAsync(uuid,BluetoothCacheMode.Cached);
        if(list.Status!=GattCommunicationStatus.Success || list.Characteristics.Count!=1)
            throw new InvalidOperationException("Apple characteristic unavailable ("+list.Status+")");
        return list.Characteristics[0];
    }
    static async Task Subscribe(GattCharacteristic item) {
        var status=await item.WriteClientCharacteristicConfigurationDescriptorAsync(
            GattClientCharacteristicConfigurationDescriptorValue.Notify);
        if(status!=GattCommunicationStatus.Success) throw new InvalidOperationException("Subscription "+status);
    }
    sealed class Monitor {
        volatile int state=-1;
        volatile int support=-1;
        volatile int changes;
        public async Task<int> Read(GattDeviceService svc,bool pause,bool requirePlayer) {
            var commands=await Characteristic(svc,Remote);
            var updates=await Characteristic(svc,Update);
            commands.ValueChanged+=(source,args)=>{support=Bytes(args.CharacteristicValue).Contains((byte)1)?1:0;};
            updates.ValueChanged+=(source,args)=>{
                var data=Bytes(args.CharacteristicValue);
                if(data.Length>=2 && data[0]==0 && data[1]==1){state=State(data);changes++;}
            };
            await Subscribe(commands);
            await Subscribe(updates);
            // Apple Media Service, Entity Player, PlaybackInfo only.
            var registered=await updates.WriteValueAsync(Buffer(0,1),GattWriteOption.WriteWithResponse);
            if(registered!=GattCommunicationStatus.Success) return Finish(4,"State request "+registered);
            for(int i=0;i<112 && state<0;i++)await Task.Delay(20);
            if(state<0) return Finish(4,"No current phone playback state");
            if(state==0) return Finish(0,"Phone paused");
            // The remote command list is a change notification. A missing
            // initial list does not require an extra wait after PlaybackInfo.
            if(state==0) return Finish(0,"Phone paused");
            if(!CanRequestPause(state,support)) return Finish(4,"Player reported no Pause command");
            if(!pause) return Finish(0,support==1 ? "Phone playing, Pause available" :
                                      "Phone playing, no command list received");
            if(requirePlayer) {
                var manager=await GlobalSystemMediaTransportControlsSessionManager.RequestAsync();
                var current=manager.GetCurrentSession();
                if(current==null || current.GetPlaybackInfo().PlaybackStatus!=Status.Playing)
                    return Finish(4,"No active PC media player");
            }
            if(!CanRequestPause(state,support)) return Finish(4,"Playback state changed");
            int before=changes;
            var answer=await commands.WriteValueAsync(Buffer(1),GattWriteOption.WriteWithResponse);
            if(answer!=GattCommunicationStatus.Success) return Finish(4,"Phone pause "+answer);
            for(int i=0;i<112;i++){
                if(changes!=before && state==0) return Finish(0,"Phone pause confirmed");
                await Task.Delay(20);
            }
            return Finish(4,"Phone pause unconfirmed");
        }
    }
    static async Task<int> Phone(string mode) {
        bool setup=mode=="setup", pause=mode=="phone-pause" || mode=="phone-auto";
        if(setup && File.Exists(Pin)){
            if(MessageBox.Show("Turn off iPhone media priority? Your Bluetooth pairing will stay saved.",
                  "OpenASHA",MessageBoxButtons.YesNo)==DialogResult.Yes) {
                File.Delete(Pin);return Finish(0,"iPhone priority off");
            }
            return Finish(0,"Settings unchanged");
        }
        string saved=pause ? Encoding.UTF8.GetString(ProtectedData.Unprotect(
            File.ReadAllBytes(Pin),null,DataProtectionScope.CurrentUser)) : null;
        var found=await DeviceInformation.FindAllAsync(GattDeviceService.GetDeviceSelectorFromUuid(Service));
        if(found.Count!=1) return Finish(4,"Expected one Apple Media Service. Found "+found.Count+".");
        if(pause && found[0].Id!=saved) return Finish(4,"Phone identity changed");
        using(var svc=await GattDeviceService.FromIdAsync(found[0].Id)) {
            if(svc==null) return Finish(4,"Windows denied access to Apple Media Service");
            using(var device=await BluetoothLEDevice.FromIdAsync(svc.Session.DeviceId.Id)) {
                if(device==null || !device.DeviceInformation.Pairing.IsPaired)
                    return Finish(4,"Windows has no paired LE device for this service");
                if(setup && MessageBox.Show("Test Pause on "+device.Name+" and enable media priority?\n\nThis will pause any media playing on this phone now. OpenASHA will also request a pause when you start listening on this PC. It never starts media or answers calls.",
                   "OpenASHA",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)
                    return Finish(0,"Settings unchanged");
                int code=await new Monitor().Read(svc,pause || setup,mode=="phone-auto");
                if(code==0 && setup) {
                    Directory.CreateDirectory(Folder);
                    File.WriteAllBytes(Pin,ProtectedData.Protect(Encoding.UTF8.GetBytes(found[0].Id),
                        null,DataProtectionScope.CurrentUser));
                    result+=". Priority enabled. Reopen OpenASHA to load it.";
                }
                return code;
            }
        }
    }
    static async Task<int> Run(string mode) {
        if(mode=="diagnose") {
            string pc;
            try {await WindowsPlayer("pc-check");pc=result;}
            catch(Exception e){pc="Windows player unavailable 0x"+e.HResult.ToString("X8");}
            int response=await Phone("phone-check");
            result=pc+Environment.NewLine+result;
            return response;
        }
        if(mode=="pc-check" || mode=="pc-pause" || mode=="pc-wait")return await WindowsPlayer(mode);
        if(mode=="setup" || mode=="phone-check" || mode=="phone-pause" || mode=="phone-auto")return await Phone(mode);
        return Finish(2,"Unknown mode");
    }
    [STAThread] static int Main(string[] args){
        string mode=args.Length==1 ? args[0] : args.Length==0 ? "diagnose" : "invalid";
        int code=1;
        SynchronizationContextSetup();
        var timer=new System.Windows.Forms.Timer{ Interval=20000 };
        timer.Tick+=delegate{timer.Stop();result="Timed out";Application.ExitThread();};
        if(mode!="setup" && mode!="pc-wait")timer.Start();
        EventHandler begin=null;
        begin=async delegate{
            Application.Idle-=begin;
            try{code=await Run(mode);}
            catch(Exception e){result=e.GetType().Name+" 0x"+e.HResult.ToString("X8")+
                (e is InvalidOperationException?" "+e.Message:"");code=4;}
            Application.ExitThread();
        };
        Application.Idle+=begin;
        Application.Run();
        timer.Dispose();
        Console.WriteLine(result);
        if(mode=="setup" || mode=="diagnose") {
            Directory.CreateDirectory(Folder);
            File.WriteAllText(Path.Combine(Folder,"phone-media-status.txt"),result);
            MessageBox.Show(result,"OpenASHA media priority");
        }
        return code;
    }
    static void SynchronizationContextSetup() {
        System.Threading.SynchronizationContext.SetSynchronizationContext(new WindowsFormsSynchronizationContext());
    }
}
