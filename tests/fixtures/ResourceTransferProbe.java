import java.io.InputStream;
import java.util.zip.CRC32;

public class ResourceTransferProbe {
    public static void main(String[] args) throws Exception {
        try (InputStream input = ResourceTransferProbe.class.getResourceAsStream("/data.bin")) {
            long start = System.nanoTime();
            byte[] data = input.readAllBytes();
            long elapsed = System.nanoTime() - start;
            CRC32 crc = new CRC32();
            crc.update(data);
            System.out.println(data.length);
            System.out.println(crc.getValue());
            System.out.println(input.read());
            System.out.println(elapsed);
        }
    }
}
