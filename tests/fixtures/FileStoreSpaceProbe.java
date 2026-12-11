import java.io.File;
import java.io.IOException;
import java.nio.file.FileStore;
import java.nio.file.FileSystemException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;

public final class FileStoreSpaceProbe {
    private interface Checked {
        long run() throws IOException;
    }

    private static void status(String label, Checked query) throws IOException {
        try {
            System.out.println(label + "|space|" + (query.run() > 0));
        } catch (FileSystemException error) {
            System.out.println(label + "|" + error.getClass().getSimpleName() + "|"
                    + Paths.get(error.getFile()).getFileName() + "|" + error.getReason());
        }
    }

    private static void legacy(String label, File file) {
        System.out.println(label + "|" + (file.getTotalSpace() != 0) + "|"
                + (file.getFreeSpace() != 0) + "|" + (file.getUsableSpace() != 0));
    }

    public static void main(String[] args) throws Exception {
        Path root = Paths.get(args[0]);
        if (args.length == 2) {
            for (String name : new String[]{"absolute-outside", "relative-outside"}) {
                Path outside = root.resolve(name);
                legacy(name, outside.toFile());
                status(name, () -> Files.getFileStore(outside).getTotalSpace());
            }
            return;
        }
        Path target = Files.createFile(root.resolve("target"));
        Path link = Files.createSymbolicLink(root.resolve("link"), target.getFileName());
        FileStore directoryStore = Files.getFileStore(root);
        FileStore targetStore = Files.getFileStore(target);
        FileStore linkedStore = Files.getFileStore(link);
        long total = directoryStore.getTotalSpace();
        long free = directoryStore.getUnallocatedSpace();
        long usable = directoryStore.getUsableSpace();
        System.out.println("stats|" + (total > 0) + "|" + (free <= total) + "|" + (usable <= free)
                + "|" + (linkedStore.getTotalSpace() == total) + "|" + (link.toFile().getTotalSpace() == total));
        System.out.println("store-identity|" + directoryStore.equals(linkedStore) + "|"
                + (targetStore.hashCode() == linkedStore.hashCode()));
        legacy("legacy-link", link.toFile());

        Path absent = root.resolve("absent");
        Path invalid = root.resolve("target/child");
        legacy("legacy-absent", absent.toFile());
        legacy("legacy-invalid", new File("invalid\0name"));
        legacy("legacy-not-directory", invalid.toFile());
        status("open-absent", () -> Files.getFileStore(absent).getTotalSpace());
        status("open-not-directory", () -> Files.getFileStore(invalid).getTotalSpace());

        Files.delete(target);
        legacy("legacy-dangling", link.toFile());
        status("open-dangling", () -> Files.getFileStore(link).getTotalSpace());
        status("removed-file-total", targetStore::getTotalSpace);
        status("removed-file-free", targetStore::getUnallocatedSpace);
        status("removed-file-usable", targetStore::getUsableSpace);
        status("dangling-store-total", linkedStore::getTotalSpace);
        status("dangling-store-attribute", () -> (Long) linkedStore.getAttribute("usableSpace"));
        Files.createFile(target);
        status("recreated-target", targetStore::getTotalSpace);
        status("restored-link-target", linkedStore::getTotalSpace);

        Files.delete(link);
        Files.createSymbolicLink(link, link.getFileName());
        legacy("legacy-loop", link.toFile());
        status("open-loop", () -> Files.getFileStore(link).getUsableSpace());
        status("existing-store-loop", linkedStore::getUsableSpace);
        Files.delete(link);
        Files.delete(target);
    }
}
