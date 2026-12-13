import java.io.*;
import java.util.*;
import java.util.jar.*;
import java.util.stream.Stream;
import java.util.zip.*;

public final class ArchiveStreamProbe {
    public static void main(String[] args) throws Exception {
        try (ZipFile zip = new ZipFile(args[0]); JarFile jar = new JarFile(args[0])) {
            System.out.println(zip.stream().count() + " " + jar.stream().count());
            try (Stream<? extends ZipEntry> stream = zip.stream()) {
                Iterator<? extends ZipEntry> entries = stream.iterator();
                while (entries.hasNext()) {
                    ZipEntry entry = entries.next();
                    System.out.println("zip " + entry.getName() + " " + entry.getSize());
                }
                try { entries.next(); throw new AssertionError(); }
                catch (NoSuchElementException expected) { System.out.println("end"); }
            }
            try (Stream<JarEntry> stream = jar.stream()) {
                stream.filter(e -> e.getName().endsWith(".txt"))
                    .forEachOrdered(e -> System.out.println("jar " + e.getName()));
            }
            System.out.println(jar.stream().findFirst().get().getName());
            System.out.println("open " + jar.size());
        }
        ZipFile zip = new ZipFile(args[0]);
        Stream<? extends ZipEntry> later = zip.stream();
        zip.close();
        try { later.findFirst(); throw new AssertionError(); }
        catch (IllegalStateException expected) { System.out.println("closed"); }
        try { zip.stream(); throw new AssertionError(); }
        catch (IllegalStateException expected) { System.out.println("closed"); }
    }
}
