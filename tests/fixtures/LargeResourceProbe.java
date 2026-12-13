package packed;

import java.io.InputStream;
import java.util.zip.CRC32;

public class LargeResourceProbe {
    public static void main(String[] args) throws Exception {
        try (InputStream input = LargeResourceProbe.class.getResourceAsStream("/data.bin")) {
            System.out.println(input.skip(23));
            byte[] data = input.readAllBytes();
            CRC32 crc = new CRC32();
            crc.update(data);
            System.out.println(data.length);
            System.out.println(crc.getValue());
            System.out.println(input.read());
        }
        try (InputStream input = LargeResourceProbe.class.getResourceAsStream("/data.bin")) {
            byte[] data = new byte[5 * 1024 * 1024 + 2];
            data[0] = 43;
            data[data.length - 1] = -3;
            System.out.println(input.read());
            System.out.println(input.read());
            System.out.println(input.readNBytes(data, 1, data.length - 2));
            CRC32 crc = new CRC32();
            crc.update(data);
            System.out.println(crc.getValue());
            System.out.println(input.available());
            System.out.println(input.read());
        }
    }
}
