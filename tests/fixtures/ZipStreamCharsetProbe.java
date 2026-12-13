import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

public class ZipStreamCharsetProbe {
    private static byte[] archive(Charset charset, String name) throws Exception {
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        try (ZipOutputStream output = new ZipOutputStream(data, charset)) {
            output.putNextEntry(new ZipEntry(name));
            output.write(42);
        }
        return data.toByteArray();
    }

    private static void read(byte[] data, Charset charset) throws Exception {
        try (ZipInputStream input = new ZipInputStream(new ByteArrayInputStream(data), charset)) {
            ZipEntry entry = input.getNextEntry();
            System.out.println(entry.getName() + "=" + input.read());
        } catch (IllegalArgumentException | java.util.zip.ZipException e) {
            System.out.println(e.getClass().getName());
            if (e instanceof java.util.zip.ZipException) {
                System.out.println(e.getMessage());
                System.out.println(e.getCause().getClass().getName());
            }
        }
    }

    private static void invalidOutput(Charset charset, String value, boolean comment) throws Exception {
        ZipOutputStream output = new ZipOutputStream(new ByteArrayOutputStream(), charset);
        try {
            if (comment) output.setComment(value);
            else output.putNextEntry(new ZipEntry(value));
            System.out.println("accepted");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getClass().getName());
        } finally {
            try { output.close(); } catch (Exception ignored) { }
        }
    }

    private static void entryComment() throws Exception {
        ZipOutputStream output = new ZipOutputStream(new ByteArrayOutputStream(), StandardCharsets.US_ASCII);
        ZipEntry entry = new ZipEntry("ascii");
        entry.setComment("星");
        String stage = "put";
        try {
            output.putNextEntry(entry);
            stage = "closeEntry";
            output.closeEntry();
            stage = "finish";
            output.finish();
            System.out.println("accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println(stage);
        } finally {
            try { output.close(); } catch (IllegalArgumentException ignored) { }
        }
    }

    private static void editedComment() throws Exception {
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        try (ZipOutputStream output = new ZipOutputStream(data, StandardCharsets.US_ASCII)) {
            ZipEntry first = new ZipEntry("one");
            first.setComment("星");
            output.putNextEntry(first);
            output.closeEntry();
            ZipEntry second = new ZipEntry("two");
            output.putNextEntry(second);
            output.closeEntry();
            first.setComment("first-final");
            second.setComment("second-final");
            output.setComment("archive-final");
        }
        String raw = new String(data.toByteArray(), StandardCharsets.ISO_8859_1);
        int first = raw.indexOf("first-final");
        int second = raw.indexOf("second-final");
        System.out.println(first > 0 && second > first && raw.endsWith("archive-final"));
    }

    public static void main(String[] args) throws Exception {
        entryComment();
        editedComment();
        Charset sjis = Charset.forName("Shift_JIS");
        byte[] japanese = archive(sjis, "資料.txt");
        read(japanese, sjis);
        read(japanese, StandardCharsets.US_ASCII);
        byte[] unicode = archive(StandardCharsets.UTF_8, "星.txt");
        read(unicode, StandardCharsets.ISO_8859_1);
        unicode[30] = (byte) 0xff;
        read(unicode, StandardCharsets.ISO_8859_1);
        invalidOutput(StandardCharsets.US_ASCII, "é", true);
        invalidOutput(StandardCharsets.ISO_8859_1, "星", false);
        invalidOutput(StandardCharsets.UTF_8, "\ud800", false);
        invalidOutput(StandardCharsets.UTF_8, "\ud800", true);
    }
}
