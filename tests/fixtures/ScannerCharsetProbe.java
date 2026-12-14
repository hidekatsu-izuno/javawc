import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.Scanner;

public class ScannerCharsetProbe {
    public static void main(String[] args) {
        byte[] data = "日本語\n🎶".getBytes(StandardCharsets.UTF_16LE);
        try (Scanner sc = new Scanner(new ByteArrayInputStream(data), StandardCharsets.UTF_16LE)) {
            System.out.println(sc.nextLine() + "/" + sc.next() + "/" + sc.hasNext());
        }
    }
}
