import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.util.Locale;

// Store only differences from the symbols already used by DateFormat.
public final class TimeNameData {
    private static final String[] PATTERNS = {"MMMM", "MMM", "LLLL", "LLL", "EEEE", "EEE", "a", "cccc", "ccc"};
    private static final int[] COLUMNS = {5, 6, 7, 8, 9, 10, 11, 9, 10};

    public static void main(String[] args) throws Exception {
        StringBuilder data = new StringBuilder();
        for (String line : Files.readAllLines(Paths.get(args[0]), StandardCharsets.UTF_8)) {
            String[] base = line.split("\t", -1);
            Locale locale = Locale.forLanguageTag(base[0]);
            for (int i = 0; i < PATTERNS.length; ++i) {
                DateTimeFormatter formatter = DateTimeFormatter.ofPattern(PATTERNS[i], locale);
                String[] names = new String[i < 4 ? 12 : i == 6 ? 2 : 8];
                LocalDate sunday = LocalDate.of(2023, 1, 1);
                for (int j = 0; j < names.length; j++) {
                    if (i < 4) names[j] = formatter.format(sunday.plusMonths(j));
                    else if (i == 6) names[j] = formatter.format(sunday.atTime(j * 12, 0));
                    else names[j] = j == 0 ? "" : formatter.format(sunday.plusDays(j - 1));
                }
                String values = String.join("\u001f", names);
                String original = base[COLUMNS[i]];
                if (!original.equals(values) && !original.equals(values + "\u001f")) {
                    data.append(base[0]).append('\t').append(i).append('\t').append(values).append('\n');
                }
            }
        }
        Files.write(Paths.get(args[1]), data.toString().getBytes(StandardCharsets.UTF_8));
    }
}
