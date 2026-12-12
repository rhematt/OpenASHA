// SPDX-License-Identifier: MIT
using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Reflection;
[assembly: AssemblyTitle("OpenASHA")]
[assembly: AssemblyProduct("OpenASHA")]
[assembly: AssemblyVersion("0.1.0.0")]

namespace OpenHearing {
    [StructLayout(LayoutKind.Sequential)]
    struct PropertyKey { public Guid Format; public uint Id; }

    [StructLayout(LayoutKind.Explicit, Size = 24)]
    struct PropVariant
    {
        [FieldOffset(0)] public ushort Type;
        [FieldOffset(8)] public uint UInt32;
        [FieldOffset(8)] public IntPtr Pointer;
    }

    // Methods are in Windows SDK vtable order. Methods marked Unused are never called.
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class DeviceEnumerator { }
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDevices
    {
        void EnumAudioEndpoints(int flow, uint states, out IDeviceCollection devices);
        [PreserveSig] int GetDefaultAudioEndpoint(int flow, int role, out IDevice device);
    }
    [ComImport, Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDeviceCollection { void GetCount(out uint count); void Item(uint index, out IDevice device); }
    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDevice
    {
        void Activate(ref Guid iid, uint context, IntPtr parameters, [MarshalAs(UnmanagedType.IUnknown)] out object service);
        void OpenPropertyStore(uint access, out IProperties properties);
    }
    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IProperties
    {
        void UnusedGetCount(); void UnusedGetAt();
        void GetValue(ref PropertyKey key, out PropVariant value);
    }
    [ComImport, Guid("1CB9AD4C-DBFA-4C32-B178-C2F568A703B2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioClient
    {
        void Initialize(int mode, uint flags, long duration, long periodicity, IntPtr format, IntPtr session);
        void GetBufferSize(out uint frames); void UnusedGetStreamLatency(); void GetCurrentPadding(out uint frames);
        void UnusedIsFormatSupported();
        void GetMixFormat(out IntPtr format);
        void UnusedGetDevicePeriod();
        void Start(); void Stop(); void UnusedReset();
        void SetEventHandle(IntPtr handle);
        void GetService(ref Guid iid, [MarshalAs(UnmanagedType.IUnknown)] out object service);
    }

    [ComImport, Guid("F294ACFC-3146-4483-A7BF-ADDCA7C260E2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioRenderClient {
        void GetBuffer(uint count, out IntPtr data);
        void ReleaseBuffer(uint count, uint flags);
    }
    [ComImport, Guid("F4B1A599-7266-4319-A8CA-E70ACB11E8CD"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAudioSessionControl {
        void GetState(out int state);
        void GetDisplayName([MarshalAs(UnmanagedType.LPWStr)] out string name);
        void SetDisplayName([MarshalAs(UnmanagedType.LPWStr)] string name, IntPtr context);
    }
    [ComImport, Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ISimpleAudioVolume {
        void SetMasterVolume(float value, IntPtr context);
        void GetMasterVolume(out float value);
        void SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, IntPtr context);
        void GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute);
    }
    // This stream contains only digital silence. It provides a per-app Windows
    // mixer control without changing any endpoint or other program's settings.
    sealed class Mixer : IDisposable {
        public static string InputName() {
            var devices=(IDevices)new DeviceEnumerator();
            IDevice input=null;
            try {
                if(devices.GetDefaultAudioEndpoint(1,2,out input)<0) return "No Windows microphone";
                IProperties props;
                input.OpenPropertyStore(0,out props);
                try {
                    var key=new PropertyKey { Format=new Guid("a45c254e-df1c-4efd-8020-67d146a850e0"),Id=14 };
                    PropVariant value;
                    props.GetValue(ref key,out value);
                    try { if(value.Type==31) return Marshal.PtrToStringUni(value.Pointer); }
                    finally { PropVariantClear(ref value); }
                } finally { Marshal.ReleaseComObject(props); }
            } finally { if(input!=null) Marshal.ReleaseComObject(input); Marshal.ReleaseComObject(devices); }
            return "Windows microphone";
        }
        [DllImport("ole32.dll")] static extern int PropVariantClear(ref PropVariant value);
        IAudioClient client;
        IAudioRenderClient render;
        ISimpleAudioVolume volume;
        IAudioSessionControl session;
        uint capacity;
        public const string Name = "OpenASHA";
        T Service<T>() {
            Guid id = typeof(T).GUID; object result;
            client.GetService(ref id, out result);
            return (T)result;
        }
        public Mixer() {
            IDevices devices = (IDevices)new DeviceEnumerator();
            IDevice output = null;
            try {
                Marshal.ThrowExceptionForHR(devices.GetDefaultAudioEndpoint(0, 1, out output));
                object obj; Guid iid = typeof(IAudioClient).GUID;
                output.Activate(ref iid, 1, IntPtr.Zero, out obj);
                client = (IAudioClient)obj;
                IntPtr format;
                client.GetMixFormat(out format);
                try { client.Initialize(0, 0x00080000, 5000000, 0, format, IntPtr.Zero); }
                finally { Marshal.FreeCoTaskMem(format); }
                render = Service<IAudioRenderClient>();
                volume = Service<ISimpleAudioVolume>();
                session = Service<IAudioSessionControl>();
                session.SetDisplayName(Name, IntPtr.Zero);
                Muted = true;
                Level = 30;
                client.GetBufferSize(out capacity);
                Tick();
                client.Start();
            } catch { Dispose(); throw; }
            finally {
                if (output != null) Marshal.ReleaseComObject(output);
                Marshal.ReleaseComObject(devices);
            }
        }
        public void Tick() {
            uint padding; client.GetCurrentPadding(out padding);
            if (padding >= capacity) return;
            IntPtr ignored;
            render.GetBuffer(capacity-padding, out ignored);
            render.ReleaseBuffer(capacity-padding, 2); // AUDCLNT_BUFFERFLAGS_SILENT
        }
        public bool Muted {
            get { bool result; volume.GetMute(out result); return result; }
            set { volume.SetMute(value, IntPtr.Zero); }
        }
        public int Level {
            get { float result; volume.GetMasterVolume(out result); return (int)Math.Round(result * 100); }
            set { volume.SetMasterVolume(value / 100f, IntPtr.Zero); }
        }
        public void Dispose() {
            if (client != null) { try { client.Stop(); } catch (COMException) {} }
            foreach (object o in new object[]{session,volume,render,client})
                if (o != null) Marshal.ReleaseComObject(o);
        }
    }


}
