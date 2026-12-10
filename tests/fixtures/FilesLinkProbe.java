import java.nio.file.FileSystemException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.attribute.FileAttribute;
import java.nio.file.attribute.PosixFilePermission;
import java.nio.file.spi.FileSystemProvider;
import java.util.Collections;

public final class FilesLinkProbe {
    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            confinement();
            return;
        }
        Path original = Paths.get("original");
        Path hard = Paths.get("hard");
        Files.write(original, new byte[] { 42 });
        System.out.println("hard=" + (hard == Files.createLink(hard, original)) + "/"
            + Files.readAllBytes(hard)[0]);
        Files.delete(original);
        System.out.println("unlinked=" + Files.notExists(original) + "/" + Files.readAllBytes(hard)[0]);

        Path nested = Files.createDirectory(Paths.get("nested"));
        Path symbolic = nested.resolve("symbolic");
        System.out.println("symbolic=" + (symbolic == Files.createSymbolicLink(symbolic, Paths.get("../hard")))
            + "/" + Files.readSymbolicLink(symbolic) + "/" + Files.readAllBytes(symbolic)[0]);
        Path alias = nested.resolve("alias");
        Files.createLink(alias, symbolic);
        System.out.println("hard-symbolic=" + Files.isSymbolicLink(alias) + "/" + Files.readSymbolicLink(alias));

        Path broken = Paths.get("broken");
        Files.createSymbolicLink(broken, Paths.get("no-such-file"));
        System.out.println("broken=" + Files.exists(broken) + "/"
            + Files.exists(broken, LinkOption.NOFOLLOW_LINKS) + "/" + Files.readSymbolicLink(broken));

        failure("hard-duplicate", () -> Files.createLink(hard, hard), true);
        failure("hard-missing", () -> Files.createLink(Paths.get("new"), original), true);
        failure("hard-directory", () -> Files.createLink(Paths.get("new"), nested), true);
        failure("symbolic-duplicate", () -> Files.createSymbolicLink(hard, original), true);
        failure("symbolic-parent", () -> Files.createSymbolicLink(original.resolve("link"), hard), true);
        failure("symbolic-empty", () -> Files.createSymbolicLink(Paths.get("new"), Paths.get("")), true);
        failure("symbolic-attribute", () -> Files.createSymbolicLink(Paths.get("new"), hard,
            attribute("other", null)), true);
        failure("symbolic-posix", () -> Files.createSymbolicLink(Paths.get("new"), hard,
            attribute("posix:permissions", Collections.singleton(PosixFilePermission.OWNER_READ))), true);
        failure("symbolic-null", () -> Files.createSymbolicLink(Paths.get("new"), null), false);
        failure("attribute-null", () -> Files.createSymbolicLink(Paths.get("new"), hard, (FileAttribute<?>) null), false);

        java.lang.reflect.Method reflected = FileSystemProvider.class.getMethod("createSymbolicLink",
            Path.class, Path.class, FileAttribute[].class);
        System.out.println("metadata=" + reflected.isVarArgs() + "/" + reflected.getExceptionTypes()[0].getName());
    }

    private static FileAttribute<Object> attribute(String name, Object value) {
        return new FileAttribute<Object>() {
            public String name() { return name; }
            public Object value() { return value; }
        };
    }

    private static void confinement() throws Exception {
        Path outside = Paths.get("/outside/untouched");
        Path source = Paths.get("inside");
        Files.write(source, new byte[] { 35 });
        failure("hard-source", () -> Files.createLink(Paths.get("hard"), outside), false);
        failure("hard-destination", () -> Files.createLink(outside, source), false);
        failure("symbolic-absolute", () -> Files.createSymbolicLink(Paths.get("absolute"), outside), false);
        failure("symbolic-destination", () -> Files.createSymbolicLink(outside, source), false);

        Path indirect = Paths.get("relative");
        Files.createSymbolicLink(indirect, Paths.get("../outside/untouched"));
        System.out.println("relative=" + Files.isSymbolicLink(indirect) + "/" + Files.isReadable(indirect));
        failure("hard-escape-parent", () -> Files.createLink(Paths.get("parent/new"), source), false);
    }

    private static void failure(String label, Action action, boolean details) throws Exception {
        try {
            action.run();
            System.out.println(label + "=success");
        } catch (FileSystemException error) {
            System.out.println(label + "=" + error.getClass().getSimpleName()
                + (details ? "/" + error.getFile() + "/" + error.getOtherFile() + "/" + error.getReason() : ""));
        } catch (RuntimeException error) {
            System.out.println(label + "=" + error.getClass().getSimpleName()
                + (details ? "/" + error.getMessage() : ""));
        }
    }

    private interface Action {
        void run() throws Exception;
    }
}
