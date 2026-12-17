import java.time.*;
import java.time.chrono.*;
import java.time.format.*;
import java.time.temporal.*;
import java.util.Locale;

public class CalendarWeekProbe {
    static void parse(DateTimeFormatter f, String text) {
        try {
            System.out.println(text + " -> " + LocalDate.parse(text, f));
        } catch (DateTimeException ex) {
            System.out.println(ex.getMessage());
        }
    }

    public static void main(String[] args) {
        LocalDate jan = LocalDate.of(2021, 1, 1);
        for (String pattern : new String[] {"cc", "ccc", "www", "WW", "eee", "ee", "YYYYwwe", "F"}) {
            try {
                System.out.println(pattern + " " + DateTimeFormatter.ofPattern(pattern, Locale.UK).format(jan));
            } catch (IllegalArgumentException ex) {
                System.out.println(ex);
            }
        }
        DateTimeFormatter base = DateTimeFormatter.ofPattern("YYYY-'W'ww-e", Locale.UK);
        for (String pattern : new String[] {"YYYYwwe", "YY-'W'ww-e", "YYYY-'W'ww-EEE", "YYYY-w-c"}) {
            DateTimeFormatter f = DateTimeFormatter.ofPattern(pattern, Locale.UK);
            parse(f, f.format(jan));
        }
        for (ResolverStyle style : ResolverStyle.values()) {
            for (String text : new String[] {"2021-W53-1", "2021-W54-1", "2020-W00-1",
                    "2020-W53-8", "2020-W53-0", "2020-W53-7"}) {
                parse(base.withResolverStyle(style), text);
            }
            DateTimeFormatter month = DateTimeFormatter.ofPattern("uuuu-MM-W-e", Locale.UK).withResolverStyle(style);
            for (String text : new String[] {"2021-01-0-1", "2021-01-0-5", "2021-01-7-1"}) parse(month, text);
        }
        for (Locale locale : new Locale[] {Locale.UK, Locale.US, Locale.FRANCE,
                Locale.forLanguageTag("en-US-u-fw-mon"), Locale.forLanguageTag("en-US-u-rg-gbzzzz")}) {
            WeekFields wf = WeekFields.of(locale);
            DateTimeFormatter week = base.withLocale(locale);
            for (Chronology cal : new Chronology[] {IsoChronology.INSTANCE, JapaneseChronology.INSTANCE,
                    MinguoChronology.INSTANCE, ThaiBuddhistChronology.INSTANCE, HijrahChronology.INSTANCE}) {
                for (String iso : new String[] {"2015-12-31", "2016-01-01", "2019-04-30", "2019-05-01",
                        "2020-08-20", "2021-01-01"}) {
                    ChronoLocalDate d = cal.date(LocalDate.parse(iso));
                    System.out.print(d);
                    for (TemporalField field : new TemporalField[] {wf.dayOfWeek(), wf.weekOfMonth(),
                            wf.weekOfYear(), wf.weekOfWeekBasedYear(), wf.weekBasedYear()}) {
                        System.out.print(" " + d.getLong(field) + "/" + d.range(field));
                    }
                    long year = d.getLong(wf.weekBasedYear());
                    System.out.println(" -> " + d.with(wf.weekBasedYear(), year + 1));
                    DateTimeFormatter f = week.withChronology(cal);
                    parse(f, f.format(d));
                    f = DateTimeFormatter.ofPattern("uuuu-MM-W-c", locale).withChronology(cal);
                    parse(f, f.format(d));
                    System.out.println(DateTimeFormatter.ofPattern("YY-w-eee", locale).format(d));
                }
            }
        }
    }
}
