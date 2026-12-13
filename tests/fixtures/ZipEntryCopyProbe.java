import java.util.jar.JarEntry;
import java.util.zip.ZipEntry;

public class ZipEntryCopyProbe {
    static class Custom extends JarEntry {
        int tag = 42;
        Custom() { super("entry"); }
    }

    static void print(ZipEntry entry) {
        System.out.println(entry.getClass().getName() + " " + entry.getName() + " "
            + entry.getComment() + " " + entry.getSize() + " " + entry.getCompressedSize()
            + " " + entry.getMethod() + " " + entry.getCrc() + " " + entry.getTime()
            + " " + entry.getExtra()[4]);
    }

    static String text(int n) { return new String(new char[n]); }

    static void limits() {
        for (int length : new int[]{65489, 65490, 65535, 65536}) {
            try {
                System.out.println(new ZipEntry(text(length)).getName().length());
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
        }
        ZipEntry entry = new ZipEntry("x");
        entry.setComment("ab");
        entry.setExtra(new byte[65486]);
        try { entry.setComment("abc"); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { entry.setExtra(new byte[65487]); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        System.out.println(entry.getComment() + " " + entry.getExtra().length);
        entry.setComment(null);
        entry.setExtra(null);
        System.out.println(((ZipEntry)entry.clone()).getExtra() == null);
    }

    public static void main(String[] args) {
        Custom source = new Custom();
        source.setComment("kept");
        source.setTime(1600000000000L);
        source.setSize(99);
        source.setCompressedSize(23);
        source.setMethod(ZipEntry.DEFLATED);
        source.setCrc(0xf0000000L);
        source.setExtra(new byte[]{1, 2, 1, 0, 7});
        ZipEntry copy = new ZipEntry(source);
        JarEntry jar = new JarEntry(source);
        JarEntry fromZip = new JarEntry(copy);
        Custom clone = (Custom)source.clone();
        source.getExtra()[4] = 9;
        source.tag++;
        source.setComment("changed");
        print(source);
        print(copy);
        print(jar);
        print(fromZip);
        print(clone);
        System.out.println(clone.tag + " " + (clone != source));
        try { new ZipEntry((ZipEntry)null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        limits();
    }
}
