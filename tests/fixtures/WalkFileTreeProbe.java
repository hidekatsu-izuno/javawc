import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.Arrays;
import java.util.Collections;

import static java.nio.file.FileVisitResult.*;

public class WalkFileTreeProbe {
    static class Visitor extends SimpleFileVisitor<Path> {
        final FileVisitResult enter, file, leave;
        int depth;
        Visitor(FileVisitResult enter, FileVisitResult file, FileVisitResult leave) {
            this.enter = enter;
            this.file = file;
            this.leave = leave;
        }
        public FileVisitResult preVisitDirectory(Path path, BasicFileAttributes attrs) throws IOException {
            System.out.println("enter " + path.getFileName() + " " + attrs.isDirectory());
            return depth++ == 0 ? super.preVisitDirectory(path, attrs) : enter;
        }
        public FileVisitResult visitFile(Path path, BasicFileAttributes attrs) {
            System.out.println("file " + path.getFileName() + " " + attrs.isDirectory());
            return file;
        }
        public FileVisitResult visitFileFailed(Path path, IOException ex) {
            System.out.println("error " + path.getFileName() + " " + ex.getClass().getSimpleName());
            return CONTINUE;
        }
        public FileVisitResult postVisitDirectory(Path path, IOException ex) {
            depth--;
            System.out.println("leave " + path.getFileName() + " " + ex);
            return leave;
        }
    }

    public static void main(String[] args) throws IOException {
        Path root = Paths.get(args[0]);
        System.out.println(Arrays.toString(FileVisitResult.values()));
        System.out.println(FileVisitResult.valueOf("SKIP_SUBTREE"));
        for (FileVisitResult action : FileVisitResult.values()) {
            System.out.println("action " + action);
            System.out.println(Files.walkFileTree(root, new Visitor(action, CONTINUE, CONTINUE)) == root);
        }
        Files.walkFileTree(root, new Visitor(CONTINUE, TERMINATE, CONTINUE));
        Files.walkFileTree(root, new Visitor(CONTINUE, CONTINUE, SKIP_SIBLINGS));
        Files.walkFileTree(root, Collections.<FileVisitOption>emptySet(), 1,
                new Visitor(CONTINUE, CONTINUE, CONTINUE));
        Files.walkFileTree(root, Collections.<FileVisitOption>emptySet(), 0,
                new Visitor(CONTINUE, CONTINUE, CONTINUE));
        Path missing = root.resolve("missing");
        Files.walkFileTree(missing, new Visitor(CONTINUE, CONTINUE, CONTINUE));
        try {
            Files.walkFileTree(missing, new SimpleFileVisitor<Path>() {});
        } catch (NoSuchFileException expected) {
            System.out.println("default failure");
        }
        Files.walkFileTree(root.resolveSibling("cycle"), Collections.singleton(FileVisitOption.FOLLOW_LINKS),
                8, new Visitor(CONTINUE, CONTINUE, CONTINUE));
        try {
            Files.walkFileTree(root, new Visitor(CONTINUE, null, CONTINUE));
        } catch (NullPointerException expected) {
            System.out.println("null result");
        }
        try {
            Files.walkFileTree(root, new SimpleFileVisitor<Path>() {
                public FileVisitResult visitFile(Path path, BasicFileAttributes attrs) throws IOException {
                    throw new IOException("from visitor");
                }
                public FileVisitResult visitFileFailed(Path path, IOException ex) {
                    throw new AssertionError();
                }
            });
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }
        final int[] count = {0};
        Files.walkFileTree(root.resolveSibling("siblings"), new SimpleFileVisitor<Path>() {
            public FileVisitResult visitFile(Path path, BasicFileAttributes attrs) {
                count[0]++;
                return SKIP_SIBLINGS;
            }
        });
        System.out.println("siblings " + count[0]);
    }
}
