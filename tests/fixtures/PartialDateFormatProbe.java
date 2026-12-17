import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.*;
import static java.time.temporal.ChronoField.*;

public class PartialDateFormatProbe {
    static void show(TemporalAccessor value, DateTimeFormatter printer) {
        try {
            System.out.println("  [" + printer.format(value) + "]");
        } catch (DateTimeException e) {
            System.out.println("  " + e);
        }
    }

    static void check(Chronology cal, ResolverStyle style, String pattern, String input) {
        DateTimeFormatter parser = DateTimeFormatter.ofPattern(pattern, Locale.US)
                .withChronology(cal).withResolverStyle(style);
        System.out.println(cal + " " + style + " " + pattern + " " + input);
        try {
            TemporalAccessor t = parser.parse(input);
            show(t, parser);
            show(t, DateTimeFormatter.ISO_LOCAL_DATE.withChronology(cal));
            show(t, DateTimeFormatter.ISO_ORDINAL_DATE.withChronology(cal));
            if (pattern.equals("MM")) show(t, DateTimeFormatter.ISO_LOCAL_DATE);
            for (String output : new String[] {"[G ][y ][uuuu ][MMMM ][dd ][DDD ][EEE]",
                    "[uuuu[-MM[-dd]]]','[MM-dd]","[HH:mm][mm][ss][.SSS]", "uuuu-MM-dd", "G y"}) {
                show(t, DateTimeFormatter.ofPattern(output, Locale.US));
            }
            show(t, new DateTimeFormatterBuilder().optionalStart().appendValue(YEAR)
                    .appendLiteral('/').appendValue(MONTH_OF_YEAR, 2).optionalEnd()
                    .optionalStart().appendValue(DAY_OF_YEAR).optionalEnd().toFormatter(Locale.US));
        } catch (DateTimeException e) {
            System.out.println(e);
        }
    }

    public static void main(String[] args) {
        for (Chronology c : new Chronology[] { IsoChronology.INSTANCE, JapaneseChronology.INSTANCE,
                ThaiBuddhistChronology.INSTANCE, MinguoChronology.INSTANCE, HijrahChronology.INSTANCE }) {
            for (ResolverStyle style : ResolverStyle.values()) {
                check(c, style, "uuuu-MM", "1445-02");
                check(c, style, "yyyy-MM", "1445-02");
                check(c, style, "MM-dd", "02-29");
                check(c, style, "DDD", "060");
                check(c, style, "MM", "13");
                check(c, style, "MM", "14");
                check(c, style, "uuuu-MM HH:mm", "1445-03 04:05");
                check(c, style, "G y", DateTimeFormatter.ofPattern("G y", Locale.US)
                        .withChronology(c).format(LocalDate.of(2024, 3, 15)));
            }
        }
        for (String[] sample : new String[][] {{"uuuu","-0123"}, {"E","Mon"}, {"mm","09"},
                {"ss","04"}, {"SSS","008"}, {"a","PM"}, {"G","BC"}, {"MMM","Aug"}}) {
            check(IsoChronology.INSTANCE, ResolverStyle.STRICT, sample[0], sample[1]);
        }
        for (ChronoField unit : new ChronoField[] {MILLI_OF_SECOND,MICRO_OF_SECOND,NANO_OF_SECOND}) {
            for (boolean seconds : new boolean[] {false,true}) {
                DateTimeFormatterBuilder b = new DateTimeFormatterBuilder();
                if (seconds) b.appendPattern("ss-");
                DateTimeFormatter f = b.appendValue(unit).toFormatter(Locale.US);
                TemporalAccessor t = f.parse(seconds ? "04-8" : "8");
                show(t, f);
                show(t, DateTimeFormatter.ofPattern("[ss][.SSSSSSSSS]"));
                for (ChronoField field : new ChronoField[] {MILLI_OF_SECOND,MICRO_OF_SECOND,NANO_OF_SECOND}) {
                    if (t.isSupported(field)) System.out.println(field + " " + t.getLong(field));
                }
            }
        }
        DateTimeFormatter mixed = new DateTimeFormatterBuilder().appendPattern("MM-dd").appendLiteral('/')
                .appendValue(new FormatterCustomFieldProbe.Digit(3)).toFormatter(Locale.US);
        show(DateTimeFormatter.ofPattern("MM-dd").parse("02-04"), mixed);
    }
}
