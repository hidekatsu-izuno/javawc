import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.zip.CRC32;
import java.util.zip.ZipEntry;
import java.util.zip.ZipException;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

public final class ZipOutputStreamProbe {
    private static final long TIME = 1593604800000L;

    private static byte[] archive() throws IOException {
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        ZipOutputStream out = new ZipOutputStream(sink, StandardCharsets.UTF_8);
        try {
            out.write(1);
        } catch (ZipException expected) {
            System.err.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
        out.setComment("archive comment");
        out.setLevel(3);
        ZipEntry compressed = new ZipEntry("テスト.txt");
        compressed.setTime(TIME);
        compressed.setComment("entry comment");
        compressed.setExtra(new byte[] {(byte) 0xfe, (byte) 0xca, 2, 0, 31, 74});
        out.putNextEntry(compressed);
        byte[] input = new byte[40000];
        for (int i = 0; i < input.length; i++) {
            input[i] = (byte) (i % 31);
        }
        out.write(input, 100, 25000);
        out.write(input, 25100, 9000);
        out.write(19);
        out.flush();
        ZipEntry stored = new ZipEntry("stored.bin");
        stored.setTime(TIME);
        stored.setMethod(ZipEntry.STORED);
        byte[] data = {10, 11, 12, 13};
        CRC32 crc = new CRC32();
        crc.update(data);
        stored.setSize(data.length);
        stored.setCrc(crc.getValue());
        out.putNextEntry(stored);
        out.write(data);
        out.closeEntry();
        try {
            out.putNextEntry(new ZipEntry("stored.bin"));
        } catch (ZipException expected) {
            System.err.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
        out.finish();
        out.finish();
        out.close();
        out.close();
        try {
            out.putNextEntry(new ZipEntry("closed"));
        } catch (IOException expected) {
            System.err.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
        }
        System.err.println(compressed.getSize() + ":" + compressed.getCrc() + ":" +
                           (compressed.getCompressedSize() > 0) + ":" + compressed.getMethod());
        System.err.println(stored.getSize() + ":" + stored.getCompressedSize() + ":" + stored.getMethod());
        return sink.toByteArray();
    }

    public static void main(String[] args) throws IOException {
        byte[] archive = archive();
        if (args.length > 0) {
            System.out.println(Base64.getEncoder().encodeToString(archive));
            return;
        }
        try (ZipInputStream input = new ZipInputStream(new ByteArrayInputStream(archive))) {
            ZipEntry entry;
            byte[] buffer = new byte[257];
            while ((entry = input.getNextEntry()) != null) {
                CRC32 crc = new CRC32();
                int count;
                while ((count = input.read(buffer, 0, buffer.length)) != -1) {
                    crc.update(buffer, 0, count);
                }
                System.out.println(entry.getName() + ":" + entry.getMethod() + ":" +
                                   entry.getSize() + ":" + (crc.getValue() == entry.getCrc()));
            }
        }
        try (ZipOutputStream invalid = new ZipOutputStream(new ByteArrayOutputStream())) {
            ZipEntry stored = new ZipEntry("missing");
            stored.setMethod(ZipEntry.STORED);
            try {
                invalid.putNextEntry(stored);
            } catch (ZipException expected) {
                System.out.println(expected.getClass().getSimpleName() + ":" + expected.getMessage());
            }
        }
    }
}
