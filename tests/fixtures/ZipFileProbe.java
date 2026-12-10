import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Base64;
import java.util.Enumeration;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

public final class ZipFileProbe {
    // ZIP containing a directory, a stored entry with central extra data and comment,
    // a 150001-byte deflated entry, and a UTF-8 entry name.
    private static final String ARCHIVE =
            "UEsDBBQAAAAAABxyil0AAAAAAAAAAAAAAAAHAAAAZm9sZGVyL1BLAwQUAAAAAAAAACEAZdiHhQUAAAAFAAAACQAHAGFscGhh" +
            "LnR4dP7KAwB6aXBhYmNkZVBLAwQUAAAACAAccopd6FamDIsDAADxSQIADAAAAGRlZmxhdGVkLnR4dO3P0wIQBgAAwGzbrmXb" +
            "NrZs27Zt21q2bdu2bfsverr7gwscIW7KbIX/q92i66Dxc1ZsPXT+zstvwaMkTJureKX6bXoOm7xgzc5jlx+8/RU6RtKM+UpX" +
            "a9yh76jpizfsPXX9ycdA4eOkyFro31rNuwwcN3v5loPnbr/4GixygjQ5i1Ws17rH0EnzV+84eun+m5+hoifJkLdU1Ubt+4yc" +
            "tmj9npPXHn8IGC528iwFy9Vs1nnA2FnLNh84e+v5l6CR4qfOUbRC3Vbdh0yct2r7kYv3Xv8IGS1x+jwlqzRs13vE1P/X7T5x" +
            "9dH7AGFj/ZO5QNkaTTv1HzNz6ab9Z24++xwkYrxU2YuUr9Oy2+AJc1duO3zh7qvvIaImSpe7ROUGbXsNn7Jw7a7jVx6++x0m" +
            "ZrJM+ctUb9Kx3+gZSzbuO33j6afA/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+" +
            "/v7+/v7+/v7+/v7+/v7+/v7+/v7+/v7+/n/r/wdQSwMEFAAACAgAHHKKXT0tZkkDAAAAAQAAAAkAAABjYWbDqS50eHQ7AABQ" +
            "SwECFAMUAAAAAAAccopdAAAAAAAAAAAAAAAABwAAAAAAAAAAABAA/UEAAAAAZm9sZGVyL1BLAQIUAxQAAAAAAAAAIQBl2IeF" +
            "BQAAAAUAAAAJAAcADAAAAAAAAACAASUAAABhbHBoYS50eHT+ygMAemlwc3RvcmVkIGNhZsOpUEsBAhQDFAAAAAgAHHKKXehW" +
            "pgyLAwAA8UkCAAwAAAAAAAAAAAAAAIABWAAAAGRlZmxhdGVkLnR4dFBLAQIUAxQAAAgIABxyil09LWZJAwAAAAEAAAAJAAAA" +
            "AAAAAAAAAACAAQ0EAABjYWbDqS50eHRQSwUGAAAAAAQABADwAAAANwQAAA0AYXJjaGl2ZSBjYWbDqQ==";

    interface Action {
        void run() throws IOException;
    }

    private static void attempt(String label, Action action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (Exception failure) {
            System.out.println(label + " " + failure);
        }
    }

    private static void enumerate(ZipFile zip) {
        Enumeration<? extends ZipEntry> entries = zip.entries();
        while (entries.hasMoreElements()) {
            ZipEntry entry = entries.nextElement();
            System.out.println(entry.getName() + " " + entry.isDirectory() + " " + entry.getSize()
                    + " " + entry.getCompressedSize() + " " + entry.getCrc() + " " + entry.getMethod());
        }
        attempt("exhausted", entries::nextElement);
    }

    private static void contents(ZipFile zip) throws IOException {
        try (InputStream raw = zip.getInputStream(new ZipEntry("alpha.txt"));
             InputStream deflated = zip.getInputStream(zip.getEntry("deflated.txt"));
             InputStream concurrent = zip.getInputStream(zip.getEntry("deflated.txt"))) {
            byte[] content = new byte[150200];
            System.out.println("initial " + raw.available() + " " + deflated.available()
                    + " " + raw.read() + " " + deflated.read() + " " + concurrent.read());
            System.out.println("raw skip " + raw.skip(1) + " " + raw.read(content, 1, 8)
                    + " " + raw.read() + " " + content[1] + " " + content[3]);
            System.out.println("deflated skip " + deflated.skip(16) + " " + deflated.read()
                    + " " + concurrent.read());
            int total = 0;
            long checksum = 0;
            while (total < 149983) {
                int count = deflated.read(content, 2, content.length - 2);
                if (count < 0)
                    throw new IOException("unexpected end of entry");
                for (int i = 0; i < count; i++)
                    checksum += content[2 + i] & 255;
                total += count;
            }
            System.out.println("deflated end " + total + " " + checksum + " "
                    + deflated.read() + " " + deflated.available());
        }
        try (InputStream unicode = zip.getInputStream(zip.getEntry("café.txt"))) {
            System.out.println("unicode " + unicode.read() + " " + unicode.read());
        }
    }

    private static void failures() throws IOException {
        attempt("missing", () -> new ZipFile("missing.zip"));
        attempt("empty", () -> new ZipFile("empty.zip"));
        attempt("bad", () -> new ZipFile("bad.zip"));
        attempt("directory", () -> new ZipFile("."));
        attempt("mode", () -> new ZipFile(new File("sample.zip"), 0));

        ZipFile zip = new ZipFile("sample.zip");
        InputStream stored = zip.getInputStream(zip.getEntry("alpha.txt"));
        InputStream compressed = zip.getInputStream(zip.getEntry("deflated.txt"));
        Enumeration<? extends ZipEntry> entries = zip.entries();
        zip.close();
        zip.close();
        System.out.println("closed name " + zip.getName());
        attempt("closed size", zip::size);
        attempt("closed entries", zip::entries);
        attempt("closed enumeration has", () -> System.out.println(entries.hasMoreElements()));
        attempt("closed enumeration next", entries::nextElement);
        attempt("closed null name", () -> zip.getEntry(null));
        attempt("closed null entry", () -> zip.getInputStream(null));
        attempt("closed stored", () -> System.out.println(stored.read()));
        attempt("closed deflated", () -> System.out.println(compressed.read()));
    }

    private static void write(String name, byte[] bytes) throws IOException {
        try (OutputStream output = Files.newOutputStream(Paths.get(name))) {
            output.write(bytes);
        }
    }

    public static void main(String[] args) throws IOException {
        byte[] archive = Base64.getDecoder().decode(ARCHIVE);
        write("sample.zip", archive);
        write("delete.zip", archive);
        write("empty.zip", new byte[0]);
        write("bad.zip", "abcdefghijklmnopq".getBytes(StandardCharsets.US_ASCII));

        try (ZipFile zip = new ZipFile(new File("sample.zip"))) {
            System.out.println(zip.getName() + " " + zip.size() + " " + zip.getComment());
            ZipEntry entry = zip.getEntry("alpha.txt");
            System.out.println("entry " + entry.getComment() + " " + Arrays.toString(entry.getExtra()));
            System.out.println("lookup " + zip.getEntry("folder").getName() + " "
                    + zip.getEntry("missing") + " " + zip.getInputStream(new ZipEntry("folder")));
            enumerate(zip);
            contents(zip);
        }

        File deleted = new File("delete.zip");
        try (ZipFile zip = new ZipFile(deleted, ZipFile.OPEN_READ | ZipFile.OPEN_DELETE)) {
            System.out.println("delete open " + zip.size());
        }
        System.out.println("delete closed " + deleted.exists());
        failures();
    }
}
