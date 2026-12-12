// SPDX-License-Identifier: MIT
// Local dashboard metadata only. Pairing records are never decrypted here.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;

namespace OpenHearing {
    sealed class SavedSets {
        readonly string root, pairs, choice;
        static readonly UTF8Encoding Utf8 = new UTF8Encoding(false,true);
        internal const int MaxName=40;

        internal SavedSets(string root) {
            this.root=Path.GetFullPath(root);
            pairs=Path.Combine(this.root,"pairs");
            choice=Path.Combine(this.root,"selected-set.txt");
        }

        internal static bool ValidKey(string key) {
            return key=="default" || (key!=null && Regex.IsMatch(key,@"\A[0-9a-f]{8}\z"));
        }

        static void CheckPath(string path) {
            try {
                if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)
                    throw new IOException("This set uses a linked file or folder.");
            } catch(FileNotFoundException) {} catch(DirectoryNotFoundException) {}
        }

        string[] Files(string key) {
            if(!ValidKey(key))throw new ArgumentException("Invalid set identifier.");
            CheckPath(root);
            bool original=key=="default";
            string dir=root;
            if(!original) {
                CheckPath(pairs);
                dir=Path.Combine(pairs,key);
                CheckPath(dir);
            }
            var files=new[]{Path.Combine(dir,original?"left-bond.dpapi":"left.dpapi"),
                            Path.Combine(dir,original?"right-bond.dpapi":"right.dpapi"),
                            Path.Combine(dir,original?"default-name.txt":"name.txt")};
            foreach(var path in files)CheckPath(path);
            return files;
        }

        internal bool Complete(string key) {
            var paths=Files(key);
            return File.Exists(paths[0]) && File.Exists(paths[1]);
        }

        static string ReadText(string path) {
            if(!File.Exists(path) || new FileInfo(path).Length>1024)return "";
            try {return File.ReadAllText(path,Utf8).Trim();}
            catch(DecoderFallbackException){return "";}
        }

        static void SaveText(string path,string text) {
            string temp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
            try {
                File.WriteAllText(temp,text,Utf8);
                if(File.Exists(path))File.Replace(temp,path,null);
                else File.Move(temp,path);
            } finally {if(File.Exists(temp))File.Delete(temp);}
        }

        internal static string Validate(string input,IEnumerable<KeyValuePair<string,string>> names,string except) {
            if(String.IsNullOrWhiteSpace(input))throw new ArgumentException("Enter a name for this set.");
            if(input.Any(Char.IsControl))throw new ArgumentException("Use a single line of text.");
            string name=input.Trim().Normalize();
            if(name.Length>MaxName)throw new ArgumentException("Use up to 40 characters.");
            if(names.Any(p=>p.Key!=except && String.Equals(p.Value.Normalize(),name,StringComparison.OrdinalIgnoreCase)))
                throw new ArgumentException("That name is already used by another set.");
            return name;
        }

        internal Dictionary<string,string> Read() {
            var result=new Dictionary<string,string>();
            var keys=new List<string>{"default"};
            CheckPath(root);
            CheckPath(pairs);
            if(Directory.Exists(pairs))
                keys.AddRange(Directory.GetDirectories(pairs).Select(Path.GetFileName)
                    .Where(k=>ValidKey(k) && k!="default").OrderBy(k=>k,StringComparer.Ordinal));
            foreach(string key in keys) {
                var paths=Files(key);
                if(!File.Exists(paths[0]) && !File.Exists(paths[1]))continue;
                string label=ReadText(paths[2]);
                if(label.Length==0 || label.Length>MaxName || label.Any(Char.IsControl))
                    label=key=="default"?"My hearing aids":"ASHA "+key.ToUpperInvariant();
                result.Add(key,label);
            }
            return result;
        }

        internal string Preferred(Dictionary<string,string> names,string current) {
            CheckPath(root);CheckPath(choice);
            string key=current??ReadText(choice);
            if(names.ContainsKey(key) && Complete(key))return key;
            return names.Keys.FirstOrDefault(Complete)??"";
        }

        internal void Select(string key) {
            if(!Complete(key))throw new IOException("This set is no longer complete.");
            CheckPath(choice);
            SaveText(choice,key);
        }

        internal void Rename(string key,string input) {
            var files=Files(key);
            if(!Complete(key))throw new IOException("This set is no longer complete.");
            SaveText(files[2],Validate(input,Read(),key));
        }

        internal void Remove(string key) {
            var files=Files(key);
            if(!File.Exists(files[0]) && !File.Exists(files[1]))
                throw new IOException("This set is no longer saved.");
            CheckPath(choice);
            var targets=files.Where(File.Exists).ToList();
            if(ReadText(choice)==key)targets.Add(choice);
            // Acquire all handles before deleting anything. An in-use or
            // read-only partner must not turn a complete pair into a half pair.
            var handles=new List<FileStream>();
            try {
                foreach(string path in targets) {
                    if((File.GetAttributes(path)&FileAttributes.ReadOnly)!=0)
                        throw new IOException("A file for this set is read-only.");
                    handles.Add(new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.Delete));
                }
                foreach(string path in targets)File.Delete(path);
            } finally {foreach(var handle in handles)handle.Dispose();}
        }
    }
}
