package packed;

import java.io.BufferedInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.zip.CRC32;

public class PackedResourceProbe {
    static final class Counter extends InputStream {
        int calls;

        @Override public int read() {
            return ++calls;
        }
    }

    public static void main(String[] args) throws Exception {
        Counter counter = new Counter();
        InputStream custom = counter;
        System.out.println(custom.read());
        System.out.println(counter.calls);
        try (InputStream buffered = new BufferedInputStream(
                PackedResourceProbe.class.getResourceAsStream("hello.txt"), 2)) {
            System.out.println(buffered.markSupported());
            buffered.mark(5);
            System.out.println(buffered.read());
            System.out.println(buffered.skip(2));
            buffered.reset();
            System.out.println(buffered.read());
        }
        try (InputStream a = PackedResourceProbe.class.getResourceAsStream("hello.txt");
             InputStream b = PackedResourceProbe.class.getResourceAsStream("/packed/hello.txt")) {
            System.out.println(a.read());
            System.out.println(a.read());
            System.out.println(b.read());
        }
        try (InputStream input = PackedResourceProbe.class.getResourceAsStream("/data.bin");
             InputStream other = PackedResourceProbe.class.getResourceAsStream("hello.txt")) {
            int hash = 0;
            for (int i = 0; i < 8195; i++) hash = hash * 31 + input.read();
            System.out.println(hash);
            System.out.println(other.read());
            System.out.println(input.available());
            byte[] slice = new byte[19];
            System.out.println(input.read(slice, 3, 13));
            System.out.println(slice[15]);
            System.out.println(input.read());
            // Stop two bytes before the next 256 KiB resource block.
            System.out.println(input.skip(256 * 1024 - 2 - 8195 - 13 - 1));
            for (int i = 0; i < 8; i++) System.out.println(input.read());
            System.out.println(input.available());
            System.out.println(input.markSupported());
            input.mark(64);
            try {
                input.reset();
                throw new AssertionError();
            } catch (IOException expected) {
                System.out.println("reset");
            }
            System.out.println(input.read());
            input.close();
            try {
                System.out.println(input.read());
            } catch (IOException expected) {
                System.out.println("closed");
            }
            System.out.println(other.read());
        }
        for (String name : args) {
            try (InputStream input = PackedResourceProbe.class.getResourceAsStream(name)) {
                if (input == null) {
                    System.out.println("missing");
                    continue;
                }
                byte[] buffer = new byte[300001];
                CRC32 crc = new CRC32();
                int count;
                while ((count = input.read(buffer, 1, 300000)) != -1) {
                    crc.update(buffer, 1, count);
                }
                System.out.println(crc.getValue());
            }
        }
        try {
            PackedResourceProbe.class.getResourceAsStream(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }
}
