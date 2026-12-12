import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.*;

public class FileOwnerProbe {
    public static void main(String[] args) throws Exception {
        Path dir = Paths.get(args[0]);
        Path file = dir.resolve("file");
        Path link = dir.resolve("dangling");
        FileSystem fs = file.getFileSystem();
        UserPrincipal user = Files.getOwner(file);
        if (args.length > 1) {
            System.out.println(user.getName().equals(Files.getAttribute(file, "unix:uid").toString()));
            return;
        }
        System.out.println(user.getName());
        System.out.println(fs.supportedFileAttributeViews().contains("owner"));
        System.out.println(user.equals(fs.getUserPrincipalLookupService()
                .lookupPrincipalByName(user.getName())));
        FileOwnerAttributeView view = Files.getFileAttributeView(file, FileOwnerAttributeView.class);
        System.out.println(view.name() + "/" + view.getOwner().equals(user));
        System.out.println(Files.setOwner(file, user) == file);
        view.setOwner(user);
        for (String key : new String[] {"owner:owner", "posix:owner", "unix:owner"}) {
            System.out.println(key + "/" + Files.getAttribute(file, key).equals(user));
            System.out.println(Files.setAttribute(file, key, user) == file);
        }
        Object uid = Files.getAttribute(file, "unix:uid");
        System.out.println(uid.equals(user.hashCode()));
        System.out.println(Files.setAttribute(file, "unix:uid", uid) == file);
        System.out.println(Files.getOwner(file).equals(user));
        FileOwnerAttributeView nofollow = fs.provider().getFileAttributeView(link,
                FileOwnerAttributeView.class, LinkOption.NOFOLLOW_LINKS);
        System.out.println(nofollow.getOwner().equals(user));
        nofollow.setOwner(user);
        System.out.println(Files.getAttribute(link, "owner:owner", LinkOption.NOFOLLOW_LINKS).equals(user));
        Files.setAttribute(link, "owner:owner", user, LinkOption.NOFOLLOW_LINKS);
        System.out.println(Files.getOwner(link, LinkOption.NOFOLLOW_LINKS).equals(user));
        try {
            Files.getOwner(link);
            throw new AssertionError();
        } catch (NoSuchFileException e) {
            System.out.println("missing target");
        }
        try {
            Files.setAttribute(file, "owner:owner", "root");
            throw new AssertionError();
        } catch (ClassCastException e) {
            System.out.println("wrong type");
        }
        try {
            view.setOwner(null);
            throw new AssertionError();
        } catch (NullPointerException e) {
            System.out.println(e.getMessage());
        }
        try {
            Files.setOwner(file, () -> "other");
            throw new AssertionError();
        } catch (ProviderMismatchException e) {
            System.out.println("provider mismatch");
        }
        try {
            view.setOwner(fs.getUserPrincipalLookupService().lookupPrincipalByGroupName("0"));
            throw new AssertionError();
        } catch (IOException e) {
            System.out.println(e.getMessage());
        }
    }
}
