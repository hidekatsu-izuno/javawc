import java.time.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class EraPatternProbe {
    static void check(DateTimeFormatter f, String text) {
        try {
            TemporalAccessor parsed = f.parse(text);
            for (ChronoField field : new ChronoField[]{ChronoField.ERA, ChronoField.YEAR_OF_ERA, ChronoField.YEAR}) {
                if (parsed.isSupported(field)) System.out.println(field + "=" + parsed.getLong(field));
            }
            if (parsed.isSupported(ChronoField.EPOCH_DAY)) System.out.println(LocalDate.from(parsed));
        } catch (DateTimeParseException ex) {
            System.out.println(ex.getMessage());
        }
    }

    public static void main(String[] args) {
        for (Locale locale : new Locale[]{Locale.US, Locale.JAPAN, Locale.FRANCE, Locale.GERMANY}) {
            for (String pattern : new String[]{"G y-MM-dd","GGG yyyy-MM-dd","GGGG y MM dd","GGGGG yyyy MM dd"}) {
                DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern,locale).withResolverStyle(ResolverStyle.STRICT);
                for (LocalDate d : new LocalDate[]{LocalDate.MIN,LocalDate.of(-1,1,1),LocalDate.of(0,2,29),
                        LocalDate.of(1,1,1),LocalDate.of(2024,3,17),LocalDate.MAX}) {
                    String text = f.format(d);
                    System.out.println(text);
                    check(f,text);
                }
            }
        }
        for (ResolverStyle style : ResolverStyle.values()) {
            String[][] cases = {{"G","BC"},{"G y","BC 2"},{"y","4"},{"G y-MM-dd","AD 0-03-01"},
                {"G y-MM-dd","BC 0-03-01"},{"G u-MM-dd","AD 0-03-01"},{"G u-MM-dd","BC 1-03-01"},
                {"G u","BC 1"},{"u y","0 1"},{"u y","-2 4"},{"G u y","BC 1 2"},
                {"G G","BC AD"},{"G y-MM-dd","XX 3-01-01"},{"G y-MM-dd","BC 1-02-29"}};
            for (String[] c : cases) {
                System.out.println(style + " " + c[1]);
                check(DateTimeFormatter.ofPattern(c[0],Locale.US).withResolverStyle(style),c[1]);
            }
        }
        try { DateTimeFormatter.ofPattern("GGGGGG"); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}
