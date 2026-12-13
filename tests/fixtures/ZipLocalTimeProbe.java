import java.io.*;
import java.nio.file.attribute.FileTime;
import java.time.*;
import java.util.TimeZone;
import java.util.zip.*;

public class ZipLocalTimeProbe {
    static void zone(String id) { TimeZone.setDefault(TimeZone.getTimeZone(id)); }
    static void show(ZipEntry e) {
        System.out.println(e.getName() + " " + e.getTimeLocal() + " " + e.getTime()
            + " " + e.getLastModifiedTime().toInstant());
    }
    static void add(ZipOutputStream out, String name, LocalDateTime time) throws IOException {
        ZipEntry e = new ZipEntry(name);
        e.setLastModifiedTime(FileTime.fromMillis(123456));
        e.setTimeLocal(time);
        show(new ZipEntry(e));
        zone("Asia/Tokyo");
        show(e);
        zone("America/New_York");
        out.putNextEntry(e);
        out.write(1);
        out.closeEntry();
    }
    public static void main(String[] args) throws Exception {
        zone("America/New_York");
        ZipEntry entry = new ZipEntry("test");
        try { entry.getTimeLocal(); }
        catch (DateTimeException expected) { System.out.println("unset"); }
        try { entry.setTimeLocal(null); }
        catch (NullPointerException expected) { System.out.println("null"); }
        entry.setTime(1710054000123L);
        show(entry);
        zone("Asia/Tokyo");
        show(entry);
        entry.setLastModifiedTime(FileTime.from(Instant.ofEpochSecond(1710054000, 123456789)));
        show(entry);
        zone("America/New_York");
        show(entry);
        if (args.length == 1) {
            try (ZipOutputStream out = new ZipOutputStream(new FileOutputStream(args[0]))) {
                add(out, "gap", LocalDateTime.of(2024,3,10,2,30,1,123456789));
                add(out, "overlap", LocalDateTime.of(2024,11,3,1,30,59,987654321));
                add(out, "old", LocalDateTime.of(1979,12,31,23,59,58,123456789));
                add(out, "first", LocalDateTime.of(1980,1,1,0,0,0,999));
                add(out, "last", LocalDateTime.of(2107,12,31,23,59,59,999999999));
                add(out, "future", LocalDateTime.of(2108,1,1,0,0,0,123456789));
            }
        }
        try (ZipInputStream zip = new ZipInputStream(new FileInputStream(args[0]));
             ZipFile file = new ZipFile(args[0])) {
            ZipEntry e;
            while ((e = zip.getNextEntry()) != null) {
                ZipEntry central = file.getEntry(e.getName());
                show(e);
                show(central);
                zone("Asia/Tokyo");
                show(e);
                show(central);
                zone("America/New_York");
            }
        }
    }
}
