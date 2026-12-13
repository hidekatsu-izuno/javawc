import java.io.*;
import java.nio.file.attribute.FileTime;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import java.util.zip.*;

public class ZipTimesProbe {
    static String micros(FileTime time) {
        return time == null ? "-" : Long.toString(time.to(TimeUnit.MICROSECONDS));
    }
    static void show(ZipEntry e) {
        System.out.println(e.getName() + " " + e.getTime() + " "
            + micros(e.getLastModifiedTime()) + " " + micros(e.getLastAccessTime())
            + " " + micros(e.getCreationTime()) + " " + Arrays.toString(e.getExtra()));
    }
    static void write(ZipOutputStream zip, String name, long us) throws Exception {
        ZipEntry entry = new ZipEntry(name);
        FileTime modified = FileTime.from(us, TimeUnit.MICROSECONDS);
        if (entry.setLastModifiedTime(modified).setLastAccessTime(FileTime.fromMillis(1610000000000L))
                .setCreationTime(FileTime.fromMillis(1600000000000L)) != entry
                || entry.getLastModifiedTime() != modified) throw new AssertionError();
        entry.setExtra(new byte[]{1,2,1,0,42});
        show(new ZipEntry(entry));
        zip.putNextEntry(entry);
        zip.write(42);
        zip.closeEntry();
    }
    public static void main(String[] args) throws Exception {
        try {
            System.out.println(ZipEntry.class.getMethod("getTimeLocal").getReturnType().getName());
        } catch (NoSuchMethodException expected) {
            System.out.println("no local time getter");
        }
        try {
            System.out.println(ZipEntry.class.getMethod("setTimeLocal", java.time.LocalDateTime.class).getName());
        } catch (NoSuchMethodException expected) {
            System.out.println("no local time setter");
        }
        ZipEntry e = new ZipEntry("manual");
        show(e);
        e.setExtra(new byte[]{85,84,9,0,5,42,0,0,0,23,0,0,0});
        show(e);
        e.setTime(1600000000123L);
        show(e);
        try { e.setLastAccessTime(null); }
        catch (NullPointerException ex) { System.out.println(ex.getMessage()); }
        if (args.length == 1) {
            try (ZipOutputStream zip = new ZipOutputStream(new FileOutputStream(args[0]))) {
                write(zip, "unix", 1700000000123456L);
                write(zip, "ntfs", 2300000000123456L);
                ZipEntry access = new ZipEntry("access");
                access.setTime(1600000000000L);
                access.setLastAccessTime(FileTime.fromMillis(1630000000000L));
                zip.putNextEntry(access);
                ZipEntry old = new ZipEntry("old");
                old.setTime(42000);
                zip.putNextEntry(old);
            }
        }
        try (ZipInputStream zip = new ZipInputStream(new FileInputStream(args[0]))) {
            ZipEntry item;
            while ((item = zip.getNextEntry()) != null) show(item);
        }
        try (ZipFile zip = new ZipFile(args[0])) {
            show(zip.getEntry("unix"));
            show(zip.getEntry("ntfs"));
            show(zip.getEntry("access"));
            show(zip.getEntry("old"));
        }
    }
}
