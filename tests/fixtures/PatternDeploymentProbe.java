import java.time.LocalDateTime;
import java.time.format.DateTimeFormatter;
import java.util.regex.Pattern;

public class PatternDeploymentProbe {
    static final String RE = "(?:red|green|blue)/(?:ON|OFF):[0-9]+";
    static final String DATE = "dd/MM/uuuu HH:mm:ss.SSSSSS";
    static final String[] INPUT = {"green/ON:1234", "blue/OFF:5", "red/OFF:1x", "red/ON:42"};
    static final LocalDateTime TIME = LocalDateTime.of(2024, 2, 29, 12, 34, 56, 123456789);

    static int batch(int mode, int count) {
        long start = System.nanoTime();
        int sum = 0;
        if (mode == 0) {
            for (int i = 0; i < count; i++)
                sum += INPUT[i & 3].matches(RE) ? 1 : 0;
        } else if (mode == 1) {
            // Keep the first use independent of String.matches' cache key.
            Pattern pattern = Pattern.compile("(?:blue|red|green)/(?:ON|OFF):[0-9]+");
            for (int i = 0; i < count; i++)
                sum += pattern.matcher(INPUT[i & 3]).matches() ? 1 : 0;
        } else if (mode == 2) {
            for (int i = 0; i < count; i++)
                sum += DateTimeFormatter.ofPattern(DATE).format(TIME).hashCode();
        } else {
            DateTimeFormatter fmt = DateTimeFormatter.ofPattern(DATE);
            for (int i = 0; i < count; i++)
                sum += LocalDateTime.parse("29/02/2024 12:34:56.123456", fmt).getNano();
        }
        long elapsed = System.nanoTime() - start;
        System.out.println(mode + " " + count + " " + sum + " " + elapsed);
        return sum;
    }

    public static void main(String[] args) {
        for (int mode = 0; mode < 4; mode++) {
            batch(mode, 1);
            for (int n = 0; n < 7; n++) batch(mode, 1000);
        }
    }
}
