import java.io.*;
import java.nio.file.attribute.FileTime;
import java.util.jar.*;
import java.util.zip.*;

public class OpenJdkArchiveProbe {
    static void check(int id, boolean ok) {
        if (!ok) throw new AssertionError("JDK-" + id);
        System.out.println("JDK-" + id + " PASS");
    }

    static byte[] stored(long millis) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ZipOutputStream zip = new ZipOutputStream(bytes)) {
            ZipEntry entry = new ZipEntry("x");
            entry.setMethod(ZipEntry.STORED);
            entry.setSize(0);
            entry.setCrc(0);
            entry.setLastModifiedTime(FileTime.fromMillis(millis));
            zip.putNextEntry(entry);
        }
        return bytes.toByteArray();
    }

    static boolean time(long millis) throws IOException {
        try (ZipInputStream in = new ZipInputStream(new ByteArrayInputStream(stored(millis)))) {
            ZipEntry entry = in.getNextEntry();
            return entry.getLastModifiedTime().toMillis() == millis
                    && entry.getLastAccessTime() == null && entry.getCreationTime() == null;
        }
    }

    static boolean crc(boolean corrupt, boolean closeEntry) throws IOException {
        byte[] bytes = stored(0);
        if (corrupt) bytes[14] = 1;
        try (ZipInputStream in = new ZipInputStream(new ByteArrayInputStream(bytes))) {
            in.getNextEntry();
            if (in.read(new byte[0]) != 0) return false;
            if (closeEntry) in.closeEntry();
            return in.read() == -1 && !corrupt;
        } catch (ZipException e) {
            return corrupt && e.getMessage().contains("CRC");
        }
    }

    static boolean manifest(String name, String version) throws IOException {
        Manifest m = new Manifest();
        m.getMainAttributes().putValue("Foo", "Bar");
        if (version != null) m.getMainAttributes().putValue(name, version);
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (JarOutputStream out = new JarOutputStream(bytes, m)) {}
        try (JarInputStream in = new JarInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            Attributes attrs = in.getManifest().getMainAttributes();
            return "Bar".equals(attrs.getValue("Foo"))
                    && (version == null ? "1.0" : version).equals(attrs.getValue(name))
                    && attrs.size() == 2
                    && m.getMainAttributes().size() == (version == null ? 1 : 2);
        }
    }

    public static void main(String[] args) throws Exception {
        check(8354799, crc(false, false) && crc(true, false) && crc(true, true));
        check(8397575, time(-2147483649000L) && time(-2147483648000L)
                && time(2147483647000L) && time(2147483648000L));
        check(6910466, manifest("Manifest-Version", null)
                && manifest("Manifest-Version", "1.1") && manifest("Signature-Version", "1.0"));
    }
}
