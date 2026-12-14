import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;

public final class FilesMismatchProbe {
    public static void main(String[] args) throws Exception {
        Path a = Path.of("a");
        Path b = Path.of("b");
        Path missing = Path.of("missing");
        System.out.println(Files.mismatch(missing, missing));
        Files.write(a, new byte[0]);
        Files.write(b, new byte[0]);
        System.out.println(Files.mismatch(a, b));
        byte[] data = new byte[16395];
        Arrays.fill(data, (byte) -1);
        Files.write(a, data);
        System.out.println(Files.mismatch(a, b));
        Files.write(b, data);
        System.out.println(Files.mismatch(a, b));
        for (int i : new int[] {0, 8191, 8192, 16394}) {
            data[i] = 2;
            Files.write(b, data);
            System.out.println(Files.mismatch(a, b));
            data[i] = -1;
        }
        Files.write(b, Arrays.copyOf(data, 8192));
        System.out.println(Files.mismatch(a, b));
        System.out.println(Files.mismatch(b, a));
        Files.write(a, Arrays.copyOf(data, 8192));
        System.out.println(Files.mismatch(a, b));
        try { Files.mismatch(a, missing); }
        catch (IOException expected) { System.out.println(expected); }
        System.out.println(Files.mismatch(a, a));
    }
}
