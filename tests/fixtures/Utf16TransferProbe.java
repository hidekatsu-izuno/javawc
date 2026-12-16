import java.math.BigDecimal;
import java.net.URI;
import java.net.http.HttpRequest;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.StandardCharsets;
import java.text.BreakIterator;
import java.text.Collator;
import java.time.LocalDate;
import java.util.Locale;

public class Utf16TransferProbe {
    private static void sample(String name, int count, long start, int result) {
        long elapsed = System.nanoTime() - start;
        System.out.println(name + " " + result + " " + (elapsed / count));
    }

    private static void encodeWindows(int length, int count) {
        CharsetEncoder encoder = StandardCharsets.UTF_8.newEncoder();
        CharBuffer input = CharBuffer.wrap("a".repeat(length).toCharArray());
        ByteBuffer output = ByteBuffer.allocate(256);
        for (int pass = 0; pass < 7; pass++) {
            int written = 0;
            long start = System.nanoTime();
            for (int i = 0; i < count; i++) {
                encoder.reset();
                input.rewind();
                do {
                    output.clear();
                    if (encoder.encode(input, output, true).isError() || output.position() == 0) {
                        throw new AssertionError("UTF-8 encoding failed");
                    }
                    written += output.position();
                } while (input.hasRemaining());
            }
            sample("CharsetEncoder-" + length, count, start, written);
        }
    }

    private static void decodeUtf8(String name, String text) {
        byte[] input = text.getBytes(StandardCharsets.UTF_8);
        for (int pass = 0; pass < 7; pass++) {
            int result = 0;
            long start = System.nanoTime();
            for (int i = 0; i < 64; i++) {
                String decoded = new String(input, StandardCharsets.UTF_8);
                result += decoded.length() + decoded.charAt(i) + decoded.charAt(decoded.length() - 1);
            }
            sample(name, 64, start, result);
        }
    }

    public static void main(String[] args) {
        System.out.println(args[0] + " " + args[0].length());
        String left = "Java日本語".repeat(128);
        String right = left + "z";
        String digits = "1234567890".repeat(8);
        String header = "abcDEF012345".repeat(96);
        Collator collator = Collator.getInstance(Locale.ROOT);
        BreakIterator iterator = BreakIterator.getCharacterInstance(Locale.ROOT);
        URI uri = URI.create("https://example.invalid/");
        for (int pass = 0; pass < 7; pass++) {
            int result = 0;
            long start = System.nanoTime();
            for (int i = 0; i < 32; i++) {
                result += collator.compare(left, right);
            }
            sample("Collator", 32, start, result);
            result = 0;
            start = System.nanoTime();
            for (int i = 0; i < 32; i++) {
                iterator.setText(left);
                result += iterator.last();
            }
            sample("BreakIterator", 32, start, result);
            result = 0;
            start = System.nanoTime();
            for (int i = 0; i < 256; i++) {
                result += new BigDecimal(digits).toPlainString().hashCode();
            }
            sample("BigDecimal", 256, start, result);
            result = 0;
            start = System.nanoTime();
            for (int i = 0; i < 512; i++) {
                result += LocalDate.parse("2024-02-29").toString().hashCode();
            }
            sample("LocalDate", 512, start, result);
            result = 0;
            start = System.nanoTime();
            for (int i = 0; i < 32; i++) {
                HttpRequest request = HttpRequest.newBuilder(uri).header("X-Test", " " + header + " ").build();
                result += request.headers().firstValue("x-test").get().hashCode();
            }
            sample("HttpRequest", 32, start, result);
        }
        encodeWindows(16, 1000);
        encodeWindows(65536, 1);
        decodeUtf8("UTF8-three-byte", "日".repeat(4096));
        decodeUtf8("UTF8-mixed", "日🙂a".repeat(1536));
        decodeUtf8("UTF8-mixed-tail", "日本語".repeat(1365) + "🙂ab");
    }
}
