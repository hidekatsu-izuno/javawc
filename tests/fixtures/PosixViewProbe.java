import java.nio.file.*;
import java.nio.file.attribute.*;
import java.util.Set;

public class PosixViewProbe {
    public static void main(String[] args) throws Exception {
        Path path = Paths.get(args[0], "file");
        System.out.println(path.getFileSystem().supportedFileAttributeViews().contains("posix"));
        PosixFileAttributeView view = Files.getFileAttributeView(path, PosixFileAttributeView.class);
        PosixFileAttributes before = Files.readAttributes(path, PosixFileAttributes.class);
        System.out.println(view.name() + "/" + before.isRegularFile() + "/" + before.size());
        System.out.println(before.owner().getName() + "/" + before.group().getName());
        System.out.println(before.owner() == before.owner());
        System.out.println(before.group() == before.group());
        System.out.println(view.getOwner().equals(before.owner()));
        System.out.println(before.fileKey().equals(view.readAttributes().fileKey()));
        System.out.println(before.lastModifiedTime().equals(Files.getLastModifiedTime(path)));
        BasicFileAttributeView basic = view;
        System.out.println(basic.readAttributes() instanceof PosixFileAttributes);
        System.out.println(Files.readAttributes(path, BasicFileAttributes.class) instanceof PosixFileAttributes);
        Set<PosixFilePermission> permissions = before.permissions();
        System.out.println(PosixFilePermissions.toString(permissions));
        permissions.clear();
        System.out.println(PosixFilePermissions.toString(before.permissions()));
        view.setPermissions(PosixFilePermissions.fromString("rw-r-----"));
        System.out.println(PosixFilePermissions.toString(Files.getPosixFilePermissions(path)));
        System.out.println(Files.setPosixFilePermissions(path, view.readAttributes().permissions()) == path);
        view.setGroup(before.group());
        for (String key : new String[]{"posix:group", "unix:group"}) {
            System.out.println(Files.getAttribute(path, key).equals(before.group()));
            System.out.println(Files.setAttribute(path, key, before.group()) == path);
        }
        Object gid = Files.getAttribute(path, "unix:gid");
        System.out.println(gid.equals(before.group().hashCode()));
        System.out.println(Files.setAttribute(path, "unix:gid", gid) == path);
        view.setOwner(before.owner());
        System.out.println(PosixFilePermissions.toString(view.readAttributes().permissions()));
        System.out.println(PosixFilePermissions.toString(before.permissions()));
        FileTime time = FileTime.fromMillis(1234567890000L);
        view.setTimes(time, null, null);
        System.out.println(view.readAttributes().lastModifiedTime().toMillis());
        Path link = Paths.get(args[0], "link");
        PosixFileAttributes symlink = Files.readAttributes(link, PosixFileAttributes.class, LinkOption.NOFOLLOW_LINKS);
        System.out.println(symlink.isSymbolicLink() + "/" + symlink.size());
        System.out.println(symlink.group().equals(before.group()));
        try {
            view.setGroup(() -> "other");
            throw new AssertionError();
        } catch (ProviderMismatchException expected) {
            System.out.println("provider mismatch");
        }
        try {
            Files.readAttributes(Paths.get(args[0], "missing"), PosixFileAttributes.class);
            throw new AssertionError();
        } catch (NoSuchFileException expected) {
            System.out.println("missing");
        }
    }
}
