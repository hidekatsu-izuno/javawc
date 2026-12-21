import java.net.URI;
import java.nio.charset.Charset;
import java.nio.file.*;
import java.nio.file.attribute.FileTime;
import java.util.*;
import java.util.zip.*;

public class ZipEncodingWriteProbe {
    static void check(String charset, String dir, String member) throws Exception {
        Path archive = Paths.get("encoded.zip");
        Map<String,String> env = new HashMap<>();
        env.put("create", "true");
        env.put("encoding", charset);
        URI uri = URI.create("jar:" + archive.toUri());
        String path = dir + "/" + member;
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            Files.createDirectory(fs.getPath(dir));
            Path file = fs.getPath(path);
            Files.write(file, new byte[]{42});
            System.out.println(Files.readAllBytes(file)[0]);
            Files.copy(file, fs.getPath(member));
            Files.setLastModifiedTime(file, FileTime.fromMillis(1700000001000L));
        }
        try (FileSystem fs = FileSystems.newFileSystem(uri, env)) {
            System.out.println(Files.isDirectory(fs.getPath(dir)) + " "
                + Files.readAllBytes(fs.getPath(path))[0] + " "
                + Files.readAllBytes(fs.getPath(member))[0]);
        }
        Charset encoding = Charset.forName(charset);
        try (ZipFile zip = new ZipFile(archive.toFile(), encoding)) {
            System.out.println(zip.getEntry(path).getName().equals(path));
        }
        Set<String> names = new TreeSet<>();
        try (ZipInputStream stream = new ZipInputStream(Files.newInputStream(archive), encoding)) {
            ZipEntry entry;
            while ((entry = stream.getNextEntry()) != null) names.add(entry.getName());
        }
        System.out.println(names.equals(new TreeSet<>(Arrays.asList(dir + "/", path, member))));
        Files.delete(archive);
    }

    public static void main(String[] args) throws Exception {
        check("windows-31j", "資料", "日本語.txt");
        // C3 A9 is also a valid UTF-8 sequence, with a different meaning.
        check("ISO-8859-1", "\u00c3\u00a9", "\u00c3\u00a9.txt");
    }
}
