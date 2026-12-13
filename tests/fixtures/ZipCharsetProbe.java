import java.io.File;
import java.io.InputStream;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.Enumeration;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

public class ZipCharsetProbe {
    static void inspect(ZipFile zip, String directory) throws Exception {
        try (ZipFile file = zip) {
            System.out.println(file.getComment());
            System.out.println(file.getEntry(directory).getName());
            Enumeration<? extends ZipEntry> entries = file.entries();
            while (entries.hasMoreElements()) {
                ZipEntry entry = entries.nextElement();
                System.out.println(entry.getName() + ":" + entry.getComment());
                if (!entry.isDirectory()) {
                    try {
                        ZipEntry found = file.getEntry(entry.getName());
                        System.out.println(found == null ? "missing" : found.getName());
                    } catch (IllegalArgumentException ex) {
                        System.out.println("unmappable");
                    }
                    try (InputStream in = file.getInputStream(entry)) {
                        System.out.println(in.read());
                    }
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        File file = new File(args[0]);
        inspect(new ZipFile(args[0], StandardCharsets.ISO_8859_1), "café");
        inspect(new ZipFile(file, StandardCharsets.ISO_8859_1), "café");
        inspect(new ZipFile(new File(args[1]), ZipFile.OPEN_READ, Charset.forName("Shift_JIS")), "資料");
        try {
            new ZipFile(file, (Charset) null).close();
        } catch (NullPointerException expected) {
            System.out.println("null charset");
        }
        try {
            new ZipFile(file, 2, StandardCharsets.ISO_8859_1).close();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid mode");
        }
    }
}
