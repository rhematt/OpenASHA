// SPDX-License-Identifier: MIT
// One-time setup. The service receives no file names, scripts, audio or keys.
using System;
using System.Diagnostics;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Text;
using System.Text.RegularExpressions;
using System.ServiceProcess;
using Microsoft.Win32;

static class SetupListener {
    const string Name="OpenASHA.Radio";
    static readonly string Folder=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"OpenASHA Radio");
    static readonly string Target=Path.Combine(Folder,"radio-service.exe");
    static readonly string Source=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"radio-service.exe");
    static readonly string Key=@"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\"+Name;

    [DllImport("advapi32", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr OpenSCManager(string machine,string database,int access);
    [DllImport("advapi32", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr CreateService(IntPtr manager,string name,string display,int access,
        int type,int start,int error,string binary,string group,IntPtr tag,string deps,string user,string password);
    [DllImport("advapi32", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr OpenService(IntPtr manager,string name,int access);
    [DllImport("advapi32", SetLastError=true)]
    static extern bool SetServiceObjectSecurity(IntPtr service,int info,byte[] descriptor);
    [DllImport("advapi32", SetLastError=true)]
    static extern bool DeleteService(IntPtr service);
    [DllImport("advapi32")]
    static extern bool CloseServiceHandle(IntPtr handle);

    static void Require(bool value) {
        if (!value) throw new Win32Exception(Marshal.GetLastWin32Error());
    }
    static string Digest(string path) {
        using (var file=File.OpenRead(path))
        using (var sha=SHA256.Create()) return BitConverter.ToString(sha.ComputeHash(file));
    }
    static string DetectBinding() {
        using(var probe=Process.Start(new ProcessStartInfo(Target,"detect") {UseShellExecute=false,
                WorkingDirectory=Folder,RedirectStandardOutput=true,CreateNoWindow=true})) {
            string result=probe.StandardOutput.ReadToEnd();
            probe.WaitForExit();
            var match=Regex.Match(result,@"(?im)^BINDING_INSTANCE=(USB\\VID_0489&PID_E0F5&MI_00\\[A-Z0-9_&]+)\r?$\n^BINDING_INF=(oem[0-9]{1,8}\.inf)\r?$");
            if (probe.ExitCode!=0 || !match.Success)
                throw new InvalidOperationException("The supported MediaTek radio or its original driver is unavailable.");
            return match.Groups[1].Value+"\n"+match.Groups[2].Value;
        }
    }
    static void RequireOriginalBinding() {
        using(var probe=Process.Start(new ProcessStartInfo(Target,"original") {
                UseShellExecute=false,WorkingDirectory=Folder,CreateNoWindow=true})) {
            probe.WaitForExit();
            if(probe.ExitCode!=0) throw new InvalidOperationException("Restore Windows Bluetooth before removing this helper.");
        }
    }
    static void VerifySafeLocation() {
        if (Directory.Exists(Folder) && (File.GetAttributes(Folder)&FileAttributes.ReparsePoint)!=0)
            throw new InvalidOperationException("The OpenASHA service folder is a linked directory.");
        if (File.Exists(Target) && (File.GetAttributes(Target)&FileAttributes.ReparsePoint)!=0)
            throw new InvalidOperationException("The OpenASHA radio helper is a linked file.");
    }
    static void Install(string sid,string expected) {
        VerifySafeLocation();
        if (Directory.Exists(Folder) || Registry.GetValue(Key,"ImagePath",null)!=null)
            throw new InvalidOperationException("Already present. Remove the previous OpenASHA helper before installing.");
        var acl=new DirectorySecurity();
        acl.SetAccessRuleProtection(true,false);
        var admins=new SecurityIdentifier("S-1-5-32-544");
        acl.SetOwner(admins);
        foreach (string id in new string[]{"S-1-5-18","S-1-5-32-544",sid}) {
            acl.AddAccessRule(new FileSystemAccessRule(new SecurityIdentifier(id),
                id==sid ? FileSystemRights.ReadAndExecute : FileSystemRights.FullControl,
                InheritanceFlags.ContainerInherit|InheritanceFlags.ObjectInherit,
                PropagationFlags.None, AccessControlType.Allow));
        }
        Directory.CreateDirectory(Folder,acl);
        bool copied=false, installed=false;
        IntPtr scm=IntPtr.Zero, service=IntPtr.Zero;
        try {
            File.Copy(Source,Target,false);
            copied=true;
            var fileAcl=File.GetAccessControl(Target);
            fileAcl.SetOwner(admins);
            File.SetAccessControl(Target,fileAcl);
            if (Digest(Target)!=expected) throw new IOException("Helper changed during setup.");
            File.WriteAllText(Path.Combine(Folder,"binding.txt"),DetectBinding(),Encoding.ASCII);
            scm=OpenSCManager(null,null,3);
            Require(scm!=IntPtr.Zero);
            service=CreateService(scm,Name,"OpenASHA Bluetooth radio helper",0xF01FF,
                        0x10,3,1,"\""+Target+"\"",null,IntPtr.Zero,null,null,null);
            Require(service!=IntPtr.Zero);
            var aclService=new RawSecurityDescriptor(
                "D:P(A;;0xf01ff;;;SY)(A;;0xf01ff;;;BA)(A;;0x134;;;"+sid+")");
            var security=new byte[aclService.BinaryLength];
            aclService.GetBinaryForm(security,0);
            Require(SetServiceObjectSecurity(service,4,security));
            installed=true;
        } finally {
            if (!installed && service!=IntPtr.Zero) DeleteService(service);
            if (service!=IntPtr.Zero) CloseServiceHandle(service);
            if (scm!=IntPtr.Zero) CloseServiceHandle(scm);
            if (!installed) {
                File.Delete(Path.Combine(Folder,"binding.txt"));
                if (copied) File.Delete(Target);
                Directory.Delete(Folder,false);
            }
        }
    }
    static void Remove() {
        VerifySafeLocation();
        string path=Registry.GetValue(Key,"ImagePath",null) as string;
        if (!String.Equals(path,"\""+Target+"\"",StringComparison.OrdinalIgnoreCase)
            || (File.GetAttributes(Folder)&FileAttributes.ReparsePoint)!=0)
            throw new InvalidOperationException("The installed service path does not match this project.");
        using (var broker=new ServiceController(Name)) {
            if (broker.Status!=ServiceControllerStatus.Stopped)
                throw new InvalidOperationException("First stop playback and wait for Bluetooth to return.");
        }
        RequireOriginalBinding();
        var scm=OpenSCManager(null,null,1);
        Require(scm!=IntPtr.Zero);
        try {
            var service=OpenService(scm,Name,0x10000);
            Require(service!=IntPtr.Zero);
            try { Require(DeleteService(service)); }
            finally { CloseServiceHandle(service); }
        } finally { CloseServiceHandle(scm); }
        File.Delete(Path.Combine(Folder,"binding.txt"));
        File.Delete(Target);
        Directory.Delete(Folder,false);
    }
    static int Main(string[] args) {
        try {
            var user=WindowsIdentity.GetCurrent();
            bool admin=new WindowsPrincipal(user).IsInRole(WindowsBuiltInRole.Administrator);
            if (args.Length==1 && (args[0]=="install" || args[0]=="remove")) {
                string mode=args[0], digest=mode=="install"?Digest(Source):"remove";
                if(admin) args=new[]{mode,user.User.Value,digest};
                else {
                string arg=mode+" "+user.User.Value+" "+digest;
                using (var p=Process.Start(new ProcessStartInfo(
                        typeof(SetupListener).Assembly.Location,arg) { Verb="runas",UseShellExecute=true,WindowStyle=ProcessWindowStyle.Hidden })) {
                    p.WaitForExit();
                    return p.ExitCode;
                }
                }
            }
            if (args.Length!=3 || !admin || user.User.Value!=args[1])
                throw new InvalidOperationException("Run setup normally from the same Windows account.");
            if (args[0]=="install") Install(args[1],args[2]);
            else if (args[0]=="remove") Remove();
            else return 2;
            return 0;
        } catch (Exception e) {
            Console.Error.WriteLine(e.Message);
            if (Environment.UserInteractive) System.Windows.Forms.MessageBox.Show(e.Message,"OpenASHA setup");
            return 1;
        }
    }
}
