// Check the public Partner Center identity with Windows, without installing the MSIX.
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;

public static class OpenPhotosIdentity {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct PackageId {
        public uint Reserved;
        public uint Architecture;
        public ulong Version;
        public string Name;
        public string Publisher;
        public string ResourceId;
        public string PublisherId;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    static extern int PackageFamilyNameFromId(ref PackageId id, ref uint length, StringBuilder familyName);

    [DllImport("userenv.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    static extern int DeriveAppContainerSidFromAppContainerName(string name, out IntPtr sid);

    [DllImport("advapi32.dll", ExactSpelling = true)]
    static extern IntPtr FreeSid(IntPtr sid);

    public static string Family(string name, string publisher) {
        var id = new PackageId { Name = name, Publisher = publisher };
        var buffer = new StringBuilder(128);
        uint count = (uint)buffer.Capacity;
        int code = PackageFamilyNameFromId(ref id, ref count, buffer);
        if (code != 0) throw new Win32Exception(code);
        return buffer.ToString();
    }

    public static string Sid(string family) {
        IntPtr sid;
        Marshal.ThrowExceptionForHR(DeriveAppContainerSidFromAppContainerName(family, out sid));
        try { return new SecurityIdentifier(sid).Value; }
        finally { FreeSid(sid); }
    }
}
