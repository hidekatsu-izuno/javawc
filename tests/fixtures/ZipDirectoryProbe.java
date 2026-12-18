import java.nio.file.*;
import java.io.*;
import java.util.*;

public class ZipDirectoryProbe {
    static int count;
    public static void main(String[] args) throws Exception {
        try (FileSystem fs = FileSystems.newFileSystem(Paths.get("sample files.zip"), (ClassLoader)null)) {
            for (String name : new String[]{"/", "dir", "/dir"}) {
                Path path = fs.getPath(name);
                count = 0;
                try (DirectoryStream<Path> stream = Files.newDirectoryStream(path, p -> {
                    count++;
                    return !p.getFileName().toString().endsWith(".txt");
                })) {
                    System.out.print(count + "/");
                    Iterator<Path> it = stream.iterator();
                    System.out.print(count + "/");
                    List<String> names = new ArrayList<>();
                    while (it.hasNext()) names.add(it.next().toString());
                    Collections.sort(names);
                    System.out.println(count + " " + names);
                    try { stream.iterator(); } catch (IllegalStateException e) { System.out.println("once"); }
                }
            }
            try (DirectoryStream<Path> stream = Files.newDirectoryStream(fs.getPath("/dir"), "hello*")) {
                for (Path p : stream) System.out.println("glob " + p);
            }
            for (String name : new String[]{"/dir/hello world", "/missing"}) {
                try (DirectoryStream<Path> stream = Files.newDirectoryStream(fs.getPath(name))) {
                    System.out.println(stream.iterator().hasNext());
                } catch (IOException ex) {
                    System.out.println(ex.getClass().getSimpleName());
                }
            }
        }
    }
}
