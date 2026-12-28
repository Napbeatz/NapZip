# NapZip - reads the real right-click menu of File Explorer after the installer hooks ran.
# Changes HKCU: meant for the build server.  pwsh tests/menu.ps1
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$tmp = Join-Path ([IO.Path]::GetTempPath()) 'napzip-menu'
New-Item -ItemType Directory -Force $tmp | Out-Null
$zip = Join-Path $tmp 'nsis.zip'
Invoke-WebRequest 'https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.11/nsis-3.11.zip' -OutFile $zip
Expand-Archive $zip $tmp -Force
& (Get-ChildItem $tmp -Recurse -Filter makensis.exe | Select-Object -First 1).FullName /V2 (Join-Path $here 'menu.nsi')
if ($LASTEXITCODE) { throw 'makensis failed' }

Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class ShellMenu {
  [ComImport, Guid("000214e6-0000-0000-c000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IShellFolder { void ParseDisplayName(); void EnumObjects(); void BindToObject(); void BindToStorage(); void CompareIDs(); void CreateViewObject(); void GetAttributesOf();
    void GetUIObjectOf(IntPtr h, uint n, [MarshalAs(UnmanagedType.LPArray)] IntPtr[] ids, ref Guid g, IntPtr r, [MarshalAs(UnmanagedType.Interface)] out object o); }
  [ComImport, Guid("000214f4-0000-0000-c000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IContextMenu2 { [PreserveSig] int QueryContextMenu(IntPtr m, uint i, uint a, uint z, uint f); [PreserveSig] int InvokeCommand(IntPtr p); [PreserveSig] int GetCommandString(IntPtr id, uint t, IntPtr r, IntPtr s, uint c); [PreserveSig] int HandleMenuMsg(uint m, IntPtr w, IntPtr l); }
  [DllImport("shell32", CharSet = CharSet.Unicode, PreserveSig = false)] static extern void SHParseDisplayName(string n, IntPtr b, out IntPtr id, uint i, out uint o);
  [DllImport("shell32", PreserveSig = false)] static extern void SHBindToParent(IntPtr id, ref Guid g, [MarshalAs(UnmanagedType.Interface)] out object o, out IntPtr last);
  [DllImport("user32")] static extern IntPtr CreatePopupMenu();
  [DllImport("user32")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32")] static extern IntPtr GetSubMenu(IntPtr m, int i);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetMenuStringW(IntPtr m, uint i, StringBuilder s, int n, uint f);
  static void Walk(IContextMenu2 c, IntPtr m, string at, List<string> o) {
    for (int i = 0; i < GetMenuItemCount(m); i++) { var s = new StringBuilder(300); GetMenuStringW(m, (uint)i, s, 300, 0x400); if (s.Length == 0) continue;
      var n = at + s.ToString().Replace("&", ""); var sub = GetSubMenu(m, i); o.Add(n);
      if (sub != IntPtr.Zero && n.Contains("NapZip")) { c.HandleMenuMsg(0x117, sub, (IntPtr)i); Walk(c, sub, n + " > ", o); } } }
  public static string[] Read(string path) { IntPtr id, last; uint x; object f, c; var gf = typeof(IShellFolder).GUID; var gc = new Guid("000214e4-0000-0000-c000-000000000046");
    SHParseDisplayName(path, IntPtr.Zero, out id, 0, out x); SHBindToParent(id, ref gf, out f, out last); ((IShellFolder)f).GetUIObjectOf(IntPtr.Zero, 1, new[] { last }, ref gc, IntPtr.Zero, out c);
    var m = CreatePopupMenu(); var cm = (IContextMenu2)c; int hr = cm.QueryContextMenu(m, 0, 1, 0x7fff, 0); if (hr < 0) Marshal.ThrowExceptionForHR(hr); var o = new List<string>(); Walk(cm, m, "", o); return o.ToArray(); }
}
'@

$files = 'a.zip', 'b.rar', 'c.txt' | ForEach-Object { $p = Join-Path $tmp $_; Set-Content $p 'x'; $p }
$dir = Join-Path $tmp 'folder'; New-Item -ItemType Directory -Force $dir | Out-Null
$compress = 'NapZip', 'NapZip > ضغط إلى ZIP', 'NapZip > ضغط بخيارات…'
$all = 'NapZip', 'NapZip > فك هنا', 'NapZip > فك في مجلد باسمه', 'NapZip > ضغط إلى ZIP', 'NapZip > ضغط بخيارات…'
$bad = 0
function Check($path, $want) {
  $got = @([ShellMenu]::Read($path) | Where-Object { $_ -like '*NapZip*' })
  $ok = ($got -join '|') -eq ($want -join '|')
  Write-Host "$(if ($ok) { '✓' } else { '✗' }) $(Split-Path $path -Leaf): $($got -join ' | ')"
  if (-not $ok) { $script:bad++; [ShellMenu]::Read($path) | ForEach-Object { Write-Host "    . $_" } }
}
$exe = Join-Path $here 'menu-test.exe'
# The four commands of 1.0.x must go away with the update.
New-Item 'HKCU:\Software\Classes\Directory\shell\NapZip3Zip\command' -Force -Value 'x' | Out-Null
Set-Item 'HKCU:\Software\Classes\Directory\shell\NapZip3Zip' 'NapZip: old'
Start-Process $exe -Wait
Check $files[0] $all; Check $files[1] $all; Check $files[2] $compress; Check $dir $compress
Start-Process $exe -ArgumentList 'remove' -Wait
Check $files[0] @(); Check $files[2] @(); Check $dir @()
Remove-Item $exe -Force
if ($bad) { throw "$bad menu check(s) failed" }
