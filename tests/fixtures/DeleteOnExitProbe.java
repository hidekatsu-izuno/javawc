import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

public final class DeleteOnExitProbe {
    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        String mode = args[1];
        Path ordered = Files.createDirectory(root.resolve("ordered"));
        Path orderedFile = Files.createFile(ordered.resolve("child"));
        ordered.toFile().deleteOnExit();
        orderedFile.toFile().deleteOnExit();
        ordered.toFile().deleteOnExit();

        Path wrongOrder = Files.createDirectory(root.resolve("wrong-order"));
        Path wrongFile = Files.createFile(wrongOrder.resolve("child"));
        wrongFile.toFile().deleteOnExit();
        wrongOrder.toFile().deleteOnExit();

        Path future = root.resolve("created-later");
        future.toFile().deleteOnExit();
        Files.createFile(future);

        Path registered = Files.createFile(root.resolve("registered-name"));
        registered.toFile().deleteOnExit();
        Files.move(registered, root.resolve("moved-away"));

        Path target = Files.createFile(root.resolve("link-target"));
        Path link = Files.createSymbolicLink(root.resolve("link"), target.getFileName());
        link.toFile().deleteOnExit();
        new File("relative").deleteOnExit();
        Files.createFile(root.resolve("relative"));

        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            try {
                Path hook = Files.createFile(root.resolve("registered-in-hook"));
                hook.toFile().deleteOnExit();
                System.out.println("hook|" + Files.exists(orderedFile) + "|" + Files.exists(hook));
            } catch (Exception problem) {
                throw new AssertionError(problem);
            }
        }));
        System.out.println("live|" + Files.exists(orderedFile) + "|" + Files.exists(link) + "|" + Files.exists(future));
        if (mode.equals("exit")) {
            System.exit(29);
        } else if (mode.equals("halt")) {
            Runtime.getRuntime().halt(31);
        } else if (mode.equals("failure")) {
            throw new IllegalStateException("intentional failure");
        }
    }
}
