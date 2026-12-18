import java.io.*;
import java.util.Arrays;
import javax.security.auth.kerberos.*;

@SuppressWarnings("removal")
public class KerberosKeyTabProbe {
    // Synthetic keys only. No KDC, host credentials or network required.
    static void entry(DataOutputStream out, String service, int type, int version, int extra) throws Exception {
        ByteArrayOutputStream buffer = new ByteArrayOutputStream();
        DataOutputStream data = new DataOutputStream(buffer);
        data.writeShort(2);
        data.writeUTF("EXAMPLE.TEST");
        data.writeUTF(service);
        data.writeUTF("node");
        data.writeInt(1);
        data.writeInt(0);
        data.writeByte(version);
        data.writeShort(type);
        byte[] fake = new byte[16];
        Arrays.fill(fake, (byte)version);
        data.writeShort(fake.length);
        data.write(fake);
        if (extra >= 0) data.writeInt(extra);
        out.writeInt(buffer.size());
        out.write(buffer.toByteArray());
    }
    static void show(KeyTab tab, KerberosPrincipal p) throws Exception {
        System.out.print(tab.exists() + " " + tab.isBound());
        for (KerberosKey k : tab.getKeys(p)) {
            System.out.print(" " + k.getKeyType() + "/" + k.getVersionNumber() + "/" + k.getEncoded()[0]
                + "/" + k.getPrincipal().equals(p));
            k.destroy();
        }
        System.out.println();
    }
    public static void main(String[] args) throws Exception {
        System.setProperty("user.home", ".");
        System.setProperty("java.security.krb5.conf", "fixture.conf");
        boolean weak = args.length > 0 && args[0].equals("weak");
        boolean config = weak || (args.length > 0 && args[0].equals("config"));
        if (weak) System.setProperty("jdk.security.krb5.name.case.sensitive", "true");
        File file = new File(config ? "custom.tab" : "krb5.keytab");
        try (FileOutputStream out = new FileOutputStream("fixture.conf")) {
            out.write(("[libdefaults]\n" + (weak ? " allow_weak_crypto = true\n" : "") + (config
              ? " default_keytab_name = FILE:absent ANY:FILE:custom.tab FILE:later\n" : "")).getBytes("UTF-8"));
        }
        KerberosPrincipal p = new KerberosPrincipal("HTTP/node@EXAMPLE.TEST");
        KerberosPrincipal other = new KerberosPrincipal("OTHER/node@EXAMPLE.TEST");
        try (DataOutputStream out = new DataOutputStream(new FileOutputStream(file))) {
            out.writeShort(0x0502);
            out.writeInt(-5);
            out.write(new byte[5]);
            entry(out, "HTTP", 17, 1, -1);
            entry(out, "HTTP", 17, 2, 300);
            entry(out, "HTTP", 17, 3, 300);
            if (args.length > 0 && args[0].equals("hole")) {
                out.writeInt(-33000);
                out.write(new byte[33000]);
            }
            entry(out, "HTTP", 17, 4, 0);
            entry(out, "HTTP", 500, 5, -1);
            entry(out, "OTHER", 17, 6, -1);
            if (config) {
                for (int kind : new int[]{1,3,16,18,19,20,23}) entry(out,"HTTP",kind,20+kind,-1);
                // Read across multiple WASI chunks without allocating guest keys for other services.
                for (int i = 0; i < 600; ++i) entry(out, "UNRELATED", 17, 1, -1);
                entry(out, "HTTP", 17, 9, -1);
            }
            out.writeInt(0);
        }
        if (args.length > 0 && args[0].equals("replace")) {
            KeyTab tab = KeyTab.getInstance(file);
            KerberosKey[] initial = tab.getKeys(p);
            if (initial.length != 4) throw new AssertionError("initial keys");
            for (KerberosKey key : initial) {
                key.destroy();
                if (!key.isDestroyed()) throw new AssertionError("key not destroyed");
                try {
                    key.getEncoded();
                    throw new AssertionError("destroyed key was readable");
                } catch (IllegalStateException expected) {}
            }
            // A valid prefix must not leak keys from a partially written file.
            try (DataOutputStream out = new DataOutputStream(new FileOutputStream(file))) {
                out.writeShort(0x0502);
                entry(out, "HTTP", 17, 7, 0);
                out.writeInt(100);
                out.writeByte(1);
            }
            if (!tab.exists() || tab.getKeys(p).length != 0)
                throw new AssertionError("stale or incomplete keys returned");
            try (DataOutputStream out = new DataOutputStream(new FileOutputStream(file))) {
                out.writeShort(0x0502);
                entry(out, "HTTP", 17, 8, 0);
            }
            KerberosKey[] updated = tab.getKeys(p);
            if (updated.length != 1 || updated[0].getVersionNumber() != 8)
                throw new AssertionError("replacement not read");
            updated[0].destroy();
            if (!file.delete() || tab.exists() || tab.getKeys(p).length != 0)
                throw new AssertionError("deleted keys returned");
            System.out.println("fresh");
            return;
        }
        show(KeyTab.getInstance(), p);
        show(KeyTab.getInstance(file), p);
        show(KeyTab.getUnboundInstance(file), other);
        show(KeyTab.getUnboundInstance(), p);
        show(KeyTab.getInstance(other,file), p);
        show(KeyTab.getInstance(p), p);
        show(KeyTab.getInstance(file), new KerberosPrincipal("http/NODE@example.test"));
        show(KeyTab.getInstance(new File("absent")), p);
        try (FileOutputStream out = new FileOutputStream("broken.tab")) {
            out.write(new byte[]{5,2,0,0,0,1,0});
        }
        show(KeyTab.getInstance(new File("broken.tab")), p);
    }
}
