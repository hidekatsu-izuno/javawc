import java.math.BigDecimal;
import java.net.URI;
import java.net.http.HttpRequest;
import java.text.BreakIterator;
import java.text.Collator;
import java.time.LocalDate;
import java.util.Locale;

public class Utf16TransferProbe {
    private static void sample(String name, int count, long start, int result) {
        long elapsed = System.nanoTime() - start;
        System.out.println(name + " " + result + " " + (elapsed / count));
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
    }
}
