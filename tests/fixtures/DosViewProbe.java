import java.io.IOException;
import java.nio.file.*;
import java.nio.file.attribute.*;

public class DosViewProbe {
    static void flags(DosFileAttributes a) {
        System.out.println(a.isReadOnly() + "/" + a.isHidden() + "/" + a.isSystem() + "/" + a.isArchive());
    }
    public static void main(String[] args) throws Exception {
        Path file = Files.write(Paths.get("file"), new byte[]{1, 2});
        DosFileAttributeView view = Files.getFileAttributeView(file, DosFileAttributeView.class);
        System.out.println(view.name() + "/" + file.getFileSystem().supportedFileAttributeViews().contains("dos"));
        DosFileAttributes initial = Files.readAttributes(file, DosFileAttributes.class);
        System.out.println(initial.isRegularFile() + "/" + initial.size());
        System.out.println(initial.fileKey().equals(Files.getAttribute(file, "fileKey")));
        BasicFileAttributeView base = view;
        System.out.println(base.readAttributes() instanceof DosFileAttributes);
        view.setArchive(true);
        view.setHidden(true);
        view.setSystem(true);
        view.setReadOnly(true);
        flags(initial);
        flags(view.readAttributes());
        System.out.println(Files.getAttribute(file, "dos:hidden"));
        view.setHidden(false);
        Files.setAttribute(file, "dos:system", false);
        FileTime modified = FileTime.fromMillis(1234567890000L);
        view.setTimes(modified, null, null);
        System.out.println(modified.equals(view.readAttributes().lastModifiedTime()));
        flags(file.getFileSystem().provider().readAttributes(file, DosFileAttributes.class));
        Path link = Files.createSymbolicLink(Paths.get("link"), file);
        flags(Files.readAttributes(link, DosFileAttributes.class));
        try {
            Files.getFileAttributeView(link, DosFileAttributeView.class, LinkOption.NOFOLLOW_LINKS).setReadOnly(false);
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println("no follow");
        }
        flags(view.readAttributes());
        try {
            Files.readAttributes(Paths.get("missing"), DosFileAttributes.class);
            throw new AssertionError();
        } catch (NoSuchFileException expected) {
            System.out.println(expected.getFile());
        }
        Files.setAttribute(file, "user:DOSATTRIB", new byte[] {1, 2});
        try {
            view.readAttributes();
            throw new AssertionError();
        } catch (IOException expected) {
            System.out.println(expected.getClass().getSimpleName() + "/" + expected.getMessage());
        }
    }
}
