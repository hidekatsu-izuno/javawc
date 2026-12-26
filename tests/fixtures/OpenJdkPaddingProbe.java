import java.time.DateTimeException;
import java.time.LocalDate;
import java.time.format.DateTimeFormatter;
import java.time.format.DateTimeFormatterBuilder;
import java.time.format.DateTimeParseException;
import java.time.temporal.ChronoField;
import java.time.temporal.IsoFields;
import java.time.temporal.TemporalAccessor;
import java.util.Locale;

public class OpenJdkPaddingProbe {
    static void expect(boolean ok, String detail) {
        if (!ok) throw new AssertionError(detail);
    }

    static void reject(DateTimeFormatter fmt, String text) {
        try {
            fmt.parse(text);
            throw new AssertionError(text);
        } catch (DateTimeParseException expected) {}
    }

    public static void main(String[] args) {
        DateTimeFormatter single = DateTimeFormatter.ofPattern("pdQ");
        DateTimeFormatter wide = new DateTimeFormatterBuilder().appendPattern("ppdQQ")
                .toFormatter(Locale.US);
        for (int month = 1; month <= 12; month++) {
            int quarter = (month + 2) / 3;
            LocalDate date = LocalDate.of(2024, month, 7);
            expect(single.format(date).equals("7" + quarter), "pdQ");
            expect(wide.format(date).equals(" 70" + quarter), "ppdQQ");
            expect(wide.format(date.withDayOfMonth(17)).equals("170" + quarter), "two digits");
            TemporalAccessor result = single.parse("7" + quarter);
            expect(result.get(ChronoField.DAY_OF_MONTH) == 7, "day");
            expect(result.isSupported(IsoFields.QUARTER_OF_YEAR), "supported");
            expect(result.getLong(IsoFields.QUARTER_OF_YEAR) == quarter, "quarter");
            expect(wide.parse(" 70" + quarter).getLong(IsoFields.QUARTER_OF_YEAR) == quarter, "pad");
        }
        LocalDate day = LocalDate.of(2024, 4, 17);
        try {
            single.format(day);
            throw new AssertionError("overflow");
        } catch (DateTimeException expected) {}
        DateTimeFormatter custom = new DateTimeFormatterBuilder().padNext(3, '_')
                .appendValue(ChronoField.DAY_OF_MONTH).appendPattern("Q").toFormatter();
        expect(custom.format(day).equals("_172"), "padNext");
        expect(custom.parse("_172").get(ChronoField.DAY_OF_MONTH) == 17, "padNext read");
        reject(single, "7");
        reject(wide, "702");
        reject(wide, "  702");
        DateTimeFormatter full = DateTimeFormatter.ofPattern("uuuu-MM-ppd QQQ qqqq QQQQQ", Locale.US);
        String label = "2024-04-17 Q2 2nd quarter 2";
        expect(full.format(day).equals(label), full.format(day));
        expect(LocalDate.parse(label, full).equals(day), "round trip");
        reject(DateTimeFormatter.ofPattern("uuuu-MM-dd Q"), "2024-04-17 3");
        expect(DateTimeFormatter.ofPattern("QQQQ", Locale.JAPAN).format(day).equals("第2四半期"), "ja");
        for (String invalid : new String[]{"p", "pp-", "p'Q'", "QQQQQQ"}) {
            try {
                DateTimeFormatter.ofPattern(invalid);
                throw new AssertionError(invalid);
            } catch (IllegalArgumentException expected) {}
        }
        expect(single.parse("72").get(IsoFields.QUARTER_OF_YEAR) == 2, "get");
        System.out.println("JDK-8193877 PASS");
    }
}
