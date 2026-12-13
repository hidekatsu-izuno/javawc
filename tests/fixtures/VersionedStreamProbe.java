import java.io.*;
import java.util.*;
import java.util.jar.*;
import java.util.stream.Stream;

public final class VersionedStreamProbe {
    static void show(String path, int version) throws Exception {
        try (JarFile jar = new JarFile(new File(path), false, JarFile.OPEN_READ,
                 Runtime.Version.parse(Integer.toString(version)))) {
            System.out.println("target " + jar.getVersion() + " " + jar.isMultiRelease());
            try (Stream<JarEntry> stream = jar.versionedStream()) {
                Iterator<JarEntry> entries = stream.iterator();
                while (entries.hasNext()) {
                    if (!entries.hasNext()) throw new AssertionError();
                    JarEntry entry = entries.next();
                    if (entry == null) { System.out.println("unresolved"); continue; }
                    try (InputStream in = jar.getInputStream(entry)) {
                        System.out.println(entry.getName() + " " + entry.getRealName() + " " + in.read());
                    }
                }
            }
            System.out.println(jar.versionedStream().count() + " " + jar.stream().count());
            System.out.println(jar.versionedStream().filter(e -> e.getName().equals("test.txt")).findFirst().get().getRealName());
        }
    }
    public static void main(String[] args) throws Exception {
        for (int v : new int[]{8,11,17,21,25}) show(args[0],v);
        show(args[1],17);
    }
}
